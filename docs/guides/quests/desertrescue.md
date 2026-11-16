# The Tourist Trap

> Generated from `quests/quest_desertrescue` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%desertrescue` (complete = `^desertrescue_complete` = 30) |
| quest points | 2 |
| journal title | ? |

## Requirements found in code

- `stat(smithing) < 20` in `[oplocu,experimental_anvil]` (quests/quest_desertrescue/scripts/quest_desertrescue.rs2)
- `stat(fletching) < 10` in `[label,make_prototype_dart]` (quests/quest_desertrescue/scripts/quest_desertrescue.rs2)
- `stat(smithing) >= 20` in `[if_button,questlist:desertrescue]` (quests/quest_desertrescue/scripts/desertrescue_journal.rs2)
- `stat(fletching) >= 10` in `[if_button,questlist:desertrescue]` (quests/quest_desertrescue/scripts/desertrescue_journal.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`always`**

- Tourist Trap
- The Tourist Trap

**`%desertrescue = ^desertrescue_not_started [0]`**

- I can start this quest by speaking to Irena after I have gone through the Shantay Pass, South of Al-Kharid.
- To complete this quest I need:-
- Level 10 Fletching.
- Level 20 Smithing.
- I have all the requirements to begin and complete this quest.
- Irena was distraught that her daughter Ana had vanished somewhere in the desert, and I agreed to help find her.

**`%desertrescue = ^desertrescue_started [1]`**

- I need to head into the desert and search for Ana
- I found some suspicious guards in the desert, who I think may know something about Ana's disappearance.

**`%desertrescue = ^desertrescue_approached_captain [3]`**

- I have a feeling Ana must be around here somewhere...
- I've killed the Mercenary Captain, I found a metal key on his body.

**`%desertrescue = ^desertrescue_killed_capt [4]`**

- I believe that Ana may be inside a desert mining camp. I should try to find a way inside.
- The key I took from the mercenary captain allowed me to gain access to the desert mining camp.

**`%desertrescue = ^desertrescue_entered_camp [5]`**

- I should look around this desert mining camp and see if I can find Ana. She could be anywhere.
- I've found a slave who says he's going to escape. I've made a deal with the salve. If I can crack the locks on his chains, he'll trade me his slaves clothes for the desert robes. Hopefully, whenn I'm dressed in slaves clothes I'll whenn be able to get deeper in to the mining cave system.

**`%desertrescue = ^desertrescue_spoken_slave [6]`**

- I should try to undo the locks on the slave in east end of the desert mining camp.
- I managed to pick the locks on the slaves chains. He seemed quite pleased.

**`%desertrescue = ^desertrescue_freed_slave [7]`**

- I need to trade my desert robes for the used slaves clothes. These will help me to move around clandestinely in the underground mine area.
- I've managed to swap the desert robes for slave robes.

**`%desertrescue = ^desertrescue_traded_clothes [8]`**

- I think I should head into the mine and look for Ana.
- I've managed to into the underground mine area and the guards haven't stopped me yet.

**`%desertrescue = ^desertrescue_entered_mine [9]`**

- I think I should head deeper into the mine and look for Ana.
- I tried to enter the mines but my way was blocked by a guard. I was sure I had to get deeper into the mines.

**`%desertrescue = ^desertrescue_finding_pineapple [10]`**

- I need to get the mine guard a 'Tenti' pineapple somehow.

**`%desertrescue = ^desertrescue_given_bedobin_key [11]`**

- Al Shabim will give me a 'Tenti' pineapple if I can steal the plans for a new secret weapon for him
- I managed to distract captain Siad and have stolen the plans.

**`%desertrescue = ^desertrescue_retrieved_plans [12]`**

- (no new text)

**`%desertrescue = ^desertrescue_shown_plans_shabim [13]`**

- Al Shabim will give me a 'Tenti' pineapple if I make him a prototype of the new secret throwing weapon.
- I have all the items I need to make the weapon.
- To make the weapon, I will need the following:-
- Hammer
- Feathers
- Bronze bar
- I've made the prototype dart tip, I should now add feathers to it.
- I've made a prototype dart , I should now take it to
- Al Shabim.
- Now I have a pineapple, I should take it to the guard.
- Al Shabim gave me a Tenti pineapple, but I seem to have misplaced it, perhaps I should get another one?
- After helping the Bedabin people get a new weapon, they gave me a pineapple which I used to bribe the mine guard into allowing me further access into the mines.
- I am sure Ana is down here somewhere...
- her
- I should find her.
- I have to find some way of getting Ana out of here...
- I found Ana working as a slave in the mine. Luckily I had a cunning plan to get her out, and stuck her in a barrel.
- I need to get Ana (and her barrel) out of this mine camp!
- I managed to smuggle her out from under the noses of the mine guards, secure her in a barrel, and take a cart ride to freedom outside the mining camp.
- I should talk to Irena at the shantay pass for my reward.
- I returned Ana to her mother Irena, who was so grateful for all of my help that she rewarded me with some training.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^desertrescue_not_started` | 0 |
| `^desertrescue_started` | 1 |
| `^desertrescue_approached_captain` | 3 |
| `^desertrescue_killed_capt` | 4 |
| `^desertrescue_entered_camp` | 5 |
| `^desertrescue_spoken_slave` | 6 |
| `^desertrescue_freed_slave` | 7 |
| `^desertrescue_traded_clothes` | 8 |
| `^desertrescue_entered_mine` | 9 |
| `^desertrescue_finding_pineapple` | 10 |
| `^desertrescue_given_bedobin_key` | 11 |
| `^desertrescue_retrieved_plans` | 12 |
| `^desertrescue_shown_plans_shabim` | 13 |
| `^desertrescue_made_dart_tip` | 14 |
| `^desertrescue_finished_dart` | 15 |
| `^desertrescue_learned_darts` | 16 |
| `^desertrescue_given_pineapple` | 17 |
| `^desertrescue_used_mine_cart` | 18 |
| `^desertrescue_caught_ana` | 19 |
| `^desertrescue_ana_minecart` | 20 |
| `^desertrescue_retrieved_ana_minecart` | 21 |
| `^desertrescue_ana_lift` | 22 |
| `^desertrescue_retrieved_ana_lift` | 23 |
| `^desertrescue_retrieved_ana_liftbarrel` | 24 |
| `^desertrescue_ana_on_mining_cart` | 25 |
| `^desertrescue_escaped` | 26 |
| `^desertrescue_saved_ana` | 27 |
| `^desertrescue_picked_first_skill` | 28 |
| `^desertrescue_picked_second_skill` | 29 |
| `^desertrescue_find_al_shabim` | 5 |
| `^desertrescue_spoke_al_shabim` | 6 |
| `^desertrescue_sailing` | 7 |
| `^desertrescue_distracted_siad` | 8 |
| `^desertrescue_lock_attempts1` | 9 |
| `^desertrescue_lock_attempts2` | 10 |
| `^desertrescue_gained_tent_access` | 11 |
| `^desertrescue_ana_minecart_barrel` | 12 |
| `^desertrescue_ana_on_lift` | 13 |
| `^desertrescue_ana_lift_barrel` | 14 |
| `^desertrescue_ana_mining_cart` | 15 |
| `^desertrescue_ready_rescue` | 16 |
| `^desertrescue_prison_coord` | 0_51_47_21_26 |
| `^desertrescue_underground_prison_coord` | 0_51_147_24_29 |
| `^desertrescue_lower_minecart_coord` | 0_51_147_39_9 |
| `^desertrescue_upper_barrel_coord` | 0_51_47_14_9 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `desertminingmercenary2` | Mercenary | 45 | Desert Mining Camp (underground) (3279,9414) ×4; Desert Mining Camp (3276,3026) ×2 |
| `rowdymineguard` | Rowdy Guard | 43 | Desert Mining Camp (underground) (3268,9417) ×5; Desert Mining Camp (3280,3026) ×3; 44 tiles from Desert Mining Camp (underground) (3286,9466) ×1 |
| `al_shabim` | Al Shabim | hide | Bedabin Camp (3171,3025) ×1 |
| `bedabin_guard` | Bedabin Nomad Guard | hide | Bedabin Camp (3170,3045) ×1 |
| `ana` | Ana | hide | 45 tiles from Desert Mining Camp (underground) (3302,9466) ×1 |
| `mining_cart_driver` | Mine cart driver | hide | Desert Mining Camp (3287,3022) ×1 |
| `desertminingcaptain` | Mercenary Captain | 47 | Desert Mining Camp (3270,3029) ×1 |
| `desertminingmercenary1` | Mercenary | 45 | Desert Mining Camp (3265,3031) ×9; Desert Mining Camp (floor 1) (3286,3036) ×1; Desert Mining Camp (underground) (3287,9416) ×1; 45 tiles from Desert Mining Camp (underground) (3299,9467) ×1 |
| `mining_slave_female` | Female slave | hide | Desert Mining Camp (underground) (3267,9428) ×13; Desert Mining Camp (3300,3016) ×2; 42 tiles from Desert Mining Camp (underground) (3273,9460) ×2; 46 tiles from Desert Mining Camp (underground) (3289,9468) ×2; +1 more places |
| `mining_slave_male` | Male slave | hide | Desert Mining Camp (underground) (3267,9431) ×17; Desert Mining Camp (3287,3016) ×5; 44 tiles from Desert Mining Camp (underground) (3266,9459) ×3; 46 tiles from Desert Mining Camp (underground) (3274,9465) ×2; +3 more places |
| `escaped_slave` | Escaping slave | hide | not placed in maps (script-spawned) |
| `slave_rowdy` | Rowdy slave | 10 | Desert Mining Camp (underground) (3273,9420) ×2 |
| `irena` | Irena | hide | Shantay Pass (3303,3113) ×1 |
| `capt_siad` | Captain Siad | hide | Desert Mining Camp (floor 1) (3291,3032) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `bedabin_tentdoor` | Tent door | Bedabin Camp (3169,3046) ×1 |
| `miningcampgateclosedl` | Gate | Desert Mining Camp (3273,3029) ×1 |
| `miningcampgateclosedr` | Gate | Desert Mining Camp (3273,3028) ×1 |
| `anatracks1` | Tracks | 50 tiles from Desert Mining Camp (3281,3072) ×1; Shantay Pass (3296,3091) ×1 |
| `cell_escape_window` | Window | Desert Mining Camp (3283,3032) ×2 |
| `ttcellclimbrock1` | Rock | Desert Mining Camp (3280,3038) ×1 |
| `ttcellclimbrock2` | Rock | Desert Mining Camp (3278,3039) ×1 |
| `ttcellclimbrock3` | Rock | Desert Mining Camp (3276,3040) ×1 |
| `ttcellclimbrock4` | Rock | Desert Mining Camp (3274,3039) ×1 |
| `capt_siad_cell_door` | Prison door | Desert Mining Camp (3287,3034) ×1 |
| `loc_2679` | Captain Siad's Desk | Desert Mining Camp (floor 1) (3290,3033) ×1 |
| `captain_siads_chest_closed` | Chest | Desert Mining Camp (floor 1) (3292,3033) ×1 |
| `capt_siad_bookcase` | Bookcase | Desert Mining Camp (floor 1) (3284,3032) ×1 |
| `loc_2682` | Mine Cart | Desert Mining Camp (3287,3023) ×1 |
| `thttmineentrancel` | Mine door entrance | Desert Mining Camp (3301,3036) ×1 |
| `thttmineentrancer` | Mine door entrance | Desert Mining Camp (3302,3036) ×1 |
| `thttmineexitl` | Mine door entrance | Desert Mining Camp (underground) (3278,9426) ×1 |
| `thttmineexitr` | Mine door entrance | Desert Mining Camp (underground) (3279,9426) ×1 |
| `experimental_anvil` | An experimental anvil | Bedabin Camp (3171,3048) ×1 |
| `undergroundcellgatel` | Gate | Desert Mining Camp (underground) (3292,9435) ×1 |
| `undergroundcellgater` | Gate | Desert Mining Camp (underground) (3292,9434) ×1 |
| `thminebarrel_full` | Barrel | Desert Mining Camp (underground) (3290,9421) ×6; Desert Mining Camp (3277,3019) ×2 |
| `thminebarrel_empty` | Barrel | Desert Mining Camp (underground) (3290,9422) ×5; Desert Mining Camp (3279,3016) ×3 |
| `ropepullthingy2` | Winch bucket | Desert Mining Camp (underground) (3292,9423) ×1 |
| `touristtrap_minecart` | Mine Cart | Desert Mining Camp (underground) (3303,9417) ×2 |
| `undergroundniceminel` | Gate | 40 tiles from Desert Mining Camp (underground) (3322,9448) ×1 |
| `undergroundniceminer` | Gate | 41 tiles from Desert Mining Camp (underground) (3323,9448) ×1 |
| `ropepullthingy` | Winch | Desert Mining Camp (3279,3017) ×1 |

## Items the quest checks for or takes

- Bronze bar (`bronze_bar`): taken, up to 1 at once
- Bronze dart (`bronze_dart`): checked
- Coins (`coins`): taken, up to 100 at once
- Desert boots (`desert_boots`): taken, up to 1 at once
- Desert robe (`desert_robe`): taken, up to 1 at once
- Desert shirt (`desert_shirt`): taken, up to 1 at once
- Feather (`feather`): taken, up to 10 at once
- Hammer (`hammer`): checked
- Metal key (`metal_key`): taken, up to 1 at once
- Slave boots (`slave_boots`): checked
- Slave robe (`slave_robe`): checked
- Slaves' shirt (`slave_shirt`): checked
- Tenti pineapple (`tentipineapple`): taken, up to 1 at once
- Ana in a barrel (`thanainabarrel`): taken, up to 1 at once
- Bedobin key (`thbedobinkey`): taken, up to 1 at once
- Technical plans (`thcaptplans`): taken, up to 1 at once
- Cell door key (`thcelldoorkey`): taken, up to 1 at once
- Wrought iron key (`thgoodminekey`): checked
- Barrel (`thminebarrel_empty`): taken, up to 1 at once
- Prototype dart (`thprotodart`): taken, up to 1 at once
- Prototype dart tip (`thprotodarttip`): taken, up to 1 at once
- Rock (`thpunishrock`): taken, up to 15 at once
- Waterskin(0) (`water_skin0`): checked
- Waterskin(1) (`water_skin1`): checked
- Waterskin(2) (`water_skin2`): checked
- Waterskin(3) (`water_skin3`): checked
- Waterskin(4) (`water_skin4`): checked

## Rewards (quest-complete block)

- see journal; rewards are given outside the complete block

## Other xp given during the quest

- 4650 fletching in `[label,irena_xpreward]`
- 4650 agility in `[label,irena_xpreward]`
- 4650 smithing in `[label,irena_xpreward]`
- 4650 thieving in `[label,irena_xpreward]`
- 4 strength in `[label,desertrescue_bend_bar]`
- 4 strength in `[label,desertrescue_bend_bar]`
- 0 agility in `[aploc2,ttcellclimbrock4]`
- 0 agility in `[label,desertrescue_climb_to_rocks]`
- 10 fletching in `[label,make_prototype_dart]`

