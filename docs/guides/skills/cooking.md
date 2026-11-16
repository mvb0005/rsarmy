# Cooking

> Generated from `skill_cooking` by `bots/tools/gen-guides.py`. Do not hand-edit. Xp values are real xp (the scripts use tenths); the world runs at xpRate 1.

## Data tables

### `cooking_generic` (58 rows)

| row | uncooked | cooked | burnt | levelrequired | experience | successchance | successchance_range | cookmessage_fire | cookmessage_range | successmessage | burnmessage | successchance_cookomatic | cantcookmessage_fire | cantcookmessage_range | additional | successchance_gauntlets | levelrequired_message |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `cooking_generic_ugthanki_meat` | Raw ugthanki meat | Ugthanki meat | Burnt meat | 1 | 40 | 40,252 | 30,253 | You cook the camel meat on the fire... | You cook the camel meat on the stove... | You cook the camel meat perfectly. | You accidentally burn the camel meat. |  |  |  |  |  |  |
| `cooking_generic_stew` | Uncooked stew | Stew | Burnt stew | 25 | 117 | 68,392 |  |  |  |  |  | 78,412 |  |  |  |  |  |
| `cooking_generic_curry` | Uncooked curry | Curry | Burnt curry | 60 | 280 | 38,332 |  |  |  |  |  |  |  |  |  |  |  |
| `cooking_generic_beef` | Raw beef | Cooked meat | Burnt meat | 1 | 30 | 128,512 |  | You cook the meat on the fire... | You cook the meat on the stove... | The meat is now nicely cooked. | You accidentally burn the meat. | 138,532 |  |  |  |  |  |
| `cooking_burn_meat` | Cooked meat | Burnt meat |  | 0 | 0 | 1,1 |  | You cook the meat on the fire... | You cook the meat on the stove... | You burn the meat. |  |  |  |  |  |  |  |
| `cooking_generic_rat_meat` | Raw rat meat | Cooked meat | Burnt meat | 1 | 30 | 128,512 |  | You cook the rat meat on the fire... | You cook the rat meat on the stove... | The rat meat is now nicely cooked. | You accidentally burn the rat meat. | 138,532 |  |  |  |  |  |
| `cooking_generic_bear_meat` | Raw bear meat | Cooked meat | Burnt meat | 1 | 30 | 128,512 |  | You cook the bear meat on the fire... | You cook the bear meat on the stove... | The bear meat is now nicely cooked. | You accidentally burn the bear meat. | 138,532 |  |  |  |  |  |
| `cooking_generic_chicken` | Raw chicken | Cooked chicken | Burnt chicken | 1 | 30 | 128,512 |  | You cook the chicken on the fire... | You cook the chicken on the stove... | The chicken is now nicely cooked. | You accidentally burn the chicken. |  |  |  |  |  |  |
| `cooking_generic_lava_eel` | Raw lava eel | Lava eel | Lava eel | 53 | 140 | 1,1 |  |  |  |  |  |  |  |  |  |  |  |
| `cooking_generic_wrapped_oomlie` | Wrapped oomlie | Cooked oomlie wrap | Burnt oomlie wrap | 50 | 30 | 106,450 | 112,476 |  |  |  |  |  |  |  |  |  |  |
| `cooking_generic_raw_oomlie` | Raw oomlie | null |  |  |  |  |  |  |  |  |  |  | The meat is far too delicate to cook like this. Perhaps you should wrap it up to protect it from the heat. | The meat is far too delicate to cook like this. Perhaps you should wrap it up to protect it from the heat. |  |  |  |
| `cooking_generic_pitta_bread` | Pitta dough | Pitta bread | Burnt pitta bread | 58 | 40 | 118,492 |  |  |  |  |  |  | You need a proper oven to cook that. |  |  |  |  |
| `cooking_generic_cake` | Uncooked cake | Cake | Burnt cake | 40 | 180 | 38,332 |  |  | You cook the cake in the oven... | You remove the cake from the oven. |  |  | You need a proper oven to cook that. |  | Cake tin |  |  |
| `cooking_generic_pizza` | Uncooked pizza | Plain pizza | Burnt pizza | 35 | 143 | 48,352 |  |  | You cook the pizza in the oven... | You remove the pizza from the oven. |  |  | You need a proper oven to cook that. |  |  |  |  |
| `cooking_generic_bread` | Bread dough | Bread | Burnt bread | 1 | 40 | 118,492 |  |  |  |  |  |  | You need a proper oven to cook that. |  |  |  |  |
| `cooking_generic_apple_pie` | Uncooked apple pie | Apple pie | Burnt pie | 30 | 130 | 58,372 |  |  | You cook the apple pie in the oven... | You remove the apple pie from the oven. |  |  | You need a proper oven to cook that. |  |  |  |  |
| `cooking_generic_meat_pie` | Uncooked meat pie | Meat pie | Burnt pie | 20 | 110 | 78,412 |  |  | You cook the meat pie in the oven... | You remove the meat pie from the oven. |  | 88,432 | You need a proper oven to cook that. |  |  |  |  |
| `cooking_generic_redberry_pie` | Uncooked berry pie | Redberry pie | Burnt pie | 10 | 78 | 98,452 |  |  | You cook the redberry pie in the oven... | You remove the redberry pie from the oven. |  | 108,462 | You need a proper oven to cook that. |  |  |  |  |
| `cooking_generic_shrimp` | Raw shrimps | Shrimps | Burnt fish | 1 | 30 | 128,512 |  |  |  | The shrimps are now nicely cooked. |  | 138,532 |  |  |  |  |  |
| `cooking_generic_anchovies` | Raw anchovies | Anchovies | Burnt fish | 1 | 30 | 128,512 |  |  |  | The anchovies are now nicely cooked. |  | 138,532 |  |  |  |  |  |
| `cooking_generic_sardine` | Raw sardine | Sardine | Burnt fish | 1 | 40 | 118,492 |  |  |  |  |  | 128,512 |  |  |  |  |  |
| `cooking_generic_salmon` | Raw salmon | Salmon | Burnt fish | 25 | 90 | 68,392 |  |  |  |  |  | 78,402 |  |  |  |  |  |
| `cooking_generic_trout` | Raw trout | Trout | Burnt fish | 15 | 70 | 88,432 |  |  |  |  |  | 98,452 |  |  |  |  |  |
| `cooking_generic_giant_carp` | Raw giant carp | Giant carp | Burnt fish | 10 | 0 | 98,452 |  |  |  |  |  | 108,472 |  |  |  |  |  |
| `cooking_generic_cod` | Raw cod | Cod | Burnt fish | 18 | 75 | 83,422 | 88,432 |  |  |  |  | 93,442 |  |  |  |  |  |
| `cooking_generic_herring` | Raw herring | Herring | Burnt fish | 5 | 50 | 108,472 |  |  |  |  |  | 118,492 |  |  |  |  |  |
| `cooking_generic_pike` | Raw pike | Pike | Burnt fish | 20 | 80 | 78,412 |  |  |  |  |  | 88,432 |  |  |  |  |  |
| `cooking_generic_mackerel` | Raw mackerel | Mackerel | Burnt fish | 10 | 60 | 98,452 |  |  |  |  |  | 108,472 |  |  |  |  |  |
| `cooking_generic_tuna` | Raw tuna | Tuna | Burnt fish | 30 | 100 | 58,372 |  |  |  |  |  |  |  |  |  |  |  |
| `cooking_generic_bass` | Raw bass | Bass | Burnt fish | 43 | 130 | 33,312 |  |  |  |  |  |  |  |  |  |  |  |
| `cooking_generic_swordfish` | Raw swordfish | Swordfish | Burnt swordfish | 45 | 140 | 18,292 | 30,310 |  |  |  |  |  |  |  |  | 30,310 |  |
| `cooking_generic_lobster` | Raw lobster | Lobster | Burnt lobster | 40 | 120 | 38,332 |  |  |  |  |  |  |  |  |  | 55,368 |  |
| `cooking_generic_shark` | Raw shark | Shark | Burnt shark | 80 | 210 | 1,202 | 1,232 |  |  |  |  |  |  |  |  | 15,270 |  |
| `cooking_generic_mantaray` | Raw manta ray | Manta ray | Burnt manta ray | 91 | 216.3 | 1,202 | 1,222 |  |  |  |  |  |  |  |  |  |  |
| `cooking_generic_seaturtle` | Raw sea turtle | Sea turtle | Burnt sea turtle | 82 | 211.3 | 1,202 | 1,222 |  |  |  |  |  |  |  |  |  |  |
| `cooking_generic_seaweed` | Seaweed | Soda ash | Soda ash | 1 | 0 | 1,1 | 1,1 | You cook the seaweed on the fire. | You put the seaweed on the stove. | The seaweed burns to ashes. | 0 |  |  |  |  |  |  |
| `cooking_generic_half_baked_gnomebowl` | Raw gnomebowl | Half baked bowl | Burnt gnomebowl | 1 | 3 | 118,492 |  |  | You briefly warm the gnome bowl in the oven... | You remove the half baked gnome bowl. | You accidentally burn the gnome bowl. |  | You need a proper oven to cook that. |  | Gnomebowl mould |  |  |
| `cooking_generic_half_baked_crunchies` | Raw crunchies | Half baked crunchy | Burnt crunchies | 1 | 3 | 118,492 |  |  | You briefly warm the crunchies in the oven... | You remove the half baked crunchies. | You accidentally burn the crunchies. |  | You need a proper oven to cook that. |  | Crunchy tray |  |  |
| `cooking_generic_half_baked_batta` | Raw batta | Half baked batta | Burnt batta | 1 | 3 | 118,492 |  |  | You briefly warm the batta in the oven... | You remove the half baked batta. | You accidentally burn the batta. |  | You need a proper oven to cook that. |  | Batta tin |  |  |
| `cooking_generic_chocolate_saturday` | Unfinished cocktail | Unfinished cocktail | null | 1 | 0 | 1,1 |  |  | You briefly warm the drink in the oven... | You remove the warm drink. |  |  | You need a proper oven to cook that. |  |  |  |  |
| `cooking_generic_drunk_dragon` | Unfinished cocktail | Drunk dragon | null | 1 | 60 | 1,1 |  |  | You briefly warm the drink in the oven... | You remove the warm drink. |  |  | You need a proper oven to cook that. |  |  |  |  |
| `cooking_generic_unfinished_gnome_batta` | Half baked batta | Odd batta | null | 1 | 0 | 1,1 |  |  | You put the batta in the oven... | You remove the batta from the oven. |  |  | You need a proper oven to cook that. |  | Batta tin |  |  |
| `cooking_generic_unfinished_gnome_crunchies` | Half baked crunchy | Odd crunchies | null | 1 | 0 | 1,1 |  |  | You put the crunchies in the oven... | You remove the crunchies from the oven. |  |  | You need a proper oven to cook that. |  | Crunchy tray |  |  |
| `cooking_generic_unfinished_gnomebowl` | Half baked bowl | Odd gnomebowl | null | 1 | 0 | 1,1 |  |  | You put the gnome bowl in the oven... | You remove the gnome bowl from the oven. |  |  | You need a proper oven to cook that. |  | Gnomebowl mould |  |  |
| `cooking_generic_raw_swamp_paste` | Raw swamp paste | Swamp paste | Swamp paste | 1 | 2 | 500,500 |  | You warm the paste over the fire. |  | It thickens into a sticky goo. |  |  |  | You need to warm that over a fire. |  |  |  |
| `cooking_generic_rabbit` | Raw rabbit | Cooked rabbit | Burnt meat | 1 | 30 | 128,512 |  | You cook the rabbit on the fire... | You cook the rabbit on the stove... | The rabbit is now nicely cooked. | You accidentally burn the rabbit. | 138,532 |  |  |  |  |  |
| `cooking_generic_karambwanji` | Raw karambwanji | Karambwanji | Ashes | 1 | 10 | 200,400 |  | You cook the karambwanji on the fire... | You cook the karambwanji on the stove... | The karambwanji is now nicely cooked. | You accidentally burn the karambwanji to ashes. |  |  |  |  |  |  |
| `cooking_generic_karambwan` | Raw karambwan | Cooked karambwan | Burnt karambwan | 1 | 190 | 70,255 |  | You cook the karambwan on the fire... | You cook the karambwan on the stove... | The karambwan is now nicely cooked. | You accidentally burn the karambwan. |  |  |  |  |  |  |
| `cooking_generic_poor_karambwan` | Raw karambwan | Cooked karambwan | Burnt karambwan | 1 | 80 | 70,255 |  | You cook the karambwan on the fire... | You cook the karambwan on the stove... | The karambwan is now poorly cooked. | You accidentally burn the karambwan. |  |  |  |  |  |  |
| `cooking_generic_jogre_bones_in_raw_karambwanji_paste` | Pasty jogre bones | Marinated j' bones | null | 30 | 100 | 1,1 |  | You cook the burnt bones on the fire... | You cook the burnt bones on the stove... | You marinate the burnt bones perfectly. |  |  |  |  |  |  | You need a Cooking level of 30 to cook jogre bones covered in raw karambwanji paste. |
| `cooking_generic_burnt_jogre_bones_in_raw_karambwanji_paste` | Pasty jogre bones | Marinated j' bones | null | 30 | 100 | 1,1 |  | You cook the burnt bones on the fire... | You cook the burnt bones on the stove... | You marinate the burnt bones perfectly. |  |  |  |  |  |  | You need a Cooking level of 30 to cook burnt jogre bones covered in raw karambwanji paste. |
| `cooking_generic_jogre_bones` | Jogre bones | Jogre bones | null | 0 | 0 | 1,1 |  |  |  | "You heat the bones, but they don't look any different." |  |  |  |  |  |  |  |
| `cooking_generic_burnt_jogre_bones` | Burnt jogre bones | Burnt jogre bones | null | 0 | 0 | 1,1 |  |  |  | "You heat the bones, but they don't look any different." |  |  |  |  |  |  |  |
| `cooking_snail_corpse1` | Thin snail | Thin snail meat | Burnt snail | 12 | 70 | 93,444 |  | You cook the thin snail on the fire... | You cook the thin snail on the stove... | The thin snail is now nicely cooked. | You accidentally burn the snail. | 103,464 |  |  |  |  | You need a Cooking level of 12 to cook thin snails. |
| `cooking_snail_corpse2` | Lean snail | Lean snail meat | Burnt snail | 17 | 80 | 93,444 | 85,428 | You cook the lean snail on the fire... | You cook the lean snail on the stove... | The lean snail is now nicely cooked. | You accidentally burn the snail. | 95,448 |  |  |  |  | You need a Cooking level of 17 to cook lean snails. |
| `cooking_snail_corpse3` | Fat snail | Fat snail meat | Burnt snail | 22 | 95 | 73,402 |  | You cook the fat snail on the fire... | You cook the fat snail on the stove... | The fat snail is now nicely cooked. | You accidentally burn the snail. | 83,422 |  |  |  |  | You need a Cooking level of 22 to cook fat snails. |
| `cooking_generic_mort_slimey_eel` | Slimey eel | Cooked slimey eel | Burnt eel | 28 | 95 | 63,382 |  | You cook the eel on the fire... | You cook the eel on the stove... | You cook an eel. | You accidentally burn the eel. |  |  |  |  |  |  |
| `cooking_generic_troll_thistle` | Troll thistle | Dried thistle | null | 1 | 0 | 1,1 |  | null |  | You dry the troll thistle over the fire. |  |  |  |  |  |  |  |

### `pizza.struct` (3 rows)

| row | productexp | product | productmessage | levelrequired | levelfailmessage |
|---|---|---|---|---|---|
| `anchovy_topping` | 39 | Anchovy pizza | Anchovies | 55 | Anchovy Pizza |
| `pineapple_topping` | 45 | Pineapple pizza | Pineapple | 65 | Pineapple Pizza |
| `meat_topping` | 26 | Meat pizza | meat | 45 | Meat Pizza |

### `pies.struct` (3 rows)

| row | product | productmessage | levelrequired | levelfailmessage |
|---|---|---|---|---|
| `uncooked_apple_pie` | Uncooked apple pie | cooking apple | 30 | an Apple Pie |
| `uncooked_meat_pie` | Uncooked meat pie | meat | 20 | a Meat Pie |
| `uncooked_redberry_pie` | Uncooked berry pie | Redberries | 10 | a Redberry Pie |

### `ugthanki_kebab.struct` (9 rows)

| row | product | productmessage | ingredient | product2 |
|---|---|---|---|---|
| `onion_kebab` | Chopped onion | Onion |  |  |
| `ugthanki_meat_kebab` | Chopped ugthanki | ugthanki_meat |  |  |
| `tomato_kebab` | Chopped tomato | Tomato |  |  |
| `chopped_onion_kebab` | Onion & tomato | Onion | Tomato | Ugthanki & onion |
| `chopped_tomato_kebab` | Ugthanki & tomato | Tomato | Ugthanki meat | Onion & tomato |
| `chopped_ugthanki_kebab` | Ugthanki & onion | meat | Onion | Ugthanki & tomato |
| `chopped_onion_tomato_kebab` | Kebab mix | tomato and onion | Ugthanki meat |  |
| `chopped_ugthanki_onion_kebab` | Kebab mix | meat and onion | Tomato |  |
| `chopped_ugthanki_tomato_kebab` | Kebab mix | meat and tomato | Onion |  |

### `gnome_cooking.struct` (3 rows)

| row | product |
|---|---|
| `crunchy_tray` | Raw crunchies |
| `gnomebowl_mould` | Raw gnomebowl |
| `batta_tin` | Raw batta |

## Level gates in scripts

| check | trigger | file |
|---|---|---|
| `stat(cooking) < 25` | `[label,make_incomplete_stew]` | skill_cooking/scripts/cooking_inv/scripts/stew/stew.rs2 |
| `stat(cooking) < 25` | `[label,make_uncooked_stew]` | skill_cooking/scripts/cooking_inv/scripts/stew/stew.rs2 |
| `stat(cooking) < 32` | `[oploc1,chefdoor]` | skill_cooking/scripts/cooking_guild.rs2 |
| `stat(cooking) < 35` | `[label,make_incomplete_pizza]` | skill_cooking/scripts/cooking_inv/scripts/pizza/pizza.rs2 |
| `stat(cooking) < 35` | `[label,make_uncooked_pizza]` | skill_cooking/scripts/cooking_inv/scripts/pizza/pizza.rs2 |
| `stat(cooking) < 35` | `[label,make_wine]` | skill_cooking/scripts/cooking_inv/scripts/wine/wine.rs2 |
| `stat(cooking) < 50` | `[label,make_oomlie_wrap]` | skill_cooking/scripts/cooking_inv/scripts/oomlie_bird_meat/oomlie_bird_meat.rs2 |
| `stat(cooking) < 50` | `[label,make_chocolate_cake]` | skill_cooking/scripts/cooking_inv/scripts/cakes/cakes.rs2 |

## Fixed xp awards in this skill's scripts

| xp | skill | trigger |
|---|---|---|
| 10 | cooking | `[label,make_oomlie_wrap]` (skill_cooking/scripts/cooking_inv/scripts/oomlie_bird_meat/oomlie_bird_meat.rs2) |
| 120 | cooking | `[label,make_ugthanki_kebab]` (skill_cooking/scripts/cooking_inv/scripts/ugthanki_kebab/ugthanki_kebab.rs2) |
| 110 | cooking | `[timer,fermenting_wine]` (skill_cooking/scripts/cooking_inv/scripts/wine/wine.rs2) |
| 110 | cooking | `[timer,fermenting_wine]` (skill_cooking/scripts/cooking_inv/scripts/wine/wine.rs2) |
| 30 | cooking | `[label,make_chocolate_cake]` (skill_cooking/scripts/cooking_inv/scripts/cakes/cakes.rs2) |
| 60 | cooking | `[proc,gnome_batta]` (skill_cooking/scripts/gnome_cooking/gnome_battas.rs2) |
| 60 | cooking | `[proc,gnome_bowl]` (skill_cooking/scripts/gnome_cooking/gnome_bowls.rs2) |
| 60 | cooking | `[label,gnome_drink_add]` (skill_cooking/scripts/gnome_cooking/gnome_cocktail_finish.rs2) |
| 30 | cooking | `[label,gnome_topping_add]` (skill_cooking/scripts/gnome_cooking/gnome_food_finish.rs2) |

## Where (map spawns of this skill's objects)

| loc | name | count | top places |
|---|---|---|---|
| `fire` | Fire | 70 | Zoo (underground) (2605,9674) ×5; Underground Pass (underground) (2424,9720) ×4; Bandit Camp (3035,3688) ×4; Kingdom of Asgarnia (underground) (2998,9812) ×3; +42 more places |
| `range` | Range | 66 | Yanille (2549,3098) ×2; White Knights' Castle (2967,3331) ×2; Cooks' Guild (3156,3410) ×2; Cooks' Guild (floor 1) (3143,3452) ×2; +50 more places |
| `fireplace` | Fireplace | 28 | Burthorpe (2909,3529) ×3; Seers' Village (2695,3466) ×2; Chaos Temple (2932,3537) ×1; Chaos Temple (floor 1) (2926,3545) ×1; +21 more places |
| `grandfireplace` | Fireplace | 17 | Agility Arena (2791,3199) ×2; Flax (2737,3460) ×2; 71 tiles from Market (3034,3297) ×1; 47 tiles from Varrock (3219,3403) ×1; +11 more places |
| `fireplacecookingpot` | Cooking pot | 10 | 57 tiles from Champions' Guild (3242,3394) ×1; East Ardougne (2594,3335) ×1; Fight Arena (2565,3159) ×1; Catherby (2798,3442) ×1; +6 more places |
| `grandfireplace_oldbrick` | Fireplace | 1 | Black Knights' Fortress (3030,3514) ×1 |
| `chefdoor` | Door | 1 | Cooks' Guild (3143,3444) ×1 |

## NPCs (map spawns)

| npc | name | count | top places |
|---|---|---|---|
| `head_chef` | Head chef | 1 | Cooks' Guild (3143,3444) ×1 |

## Other cooking xp sources (stat_advance calls outside this directory)

- `quests/quest_chompybird`: 3 call(s)
- `quests/quest_tbwt`: 2 call(s)
- `quests/quest_cook`: 1 call(s)
- `quests/quest_fluffs`: 1 call(s)
- `quests/quest_hero`: 1 call(s)
- `_test/scripts`: 1 call(s)
- `areas/area_karamja`: 1 call(s)
- `areas/area_gnome`: 1 call(s)

