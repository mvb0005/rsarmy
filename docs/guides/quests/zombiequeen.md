# Shilo Village

> Generated from `quests/quest_zombiequeen` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%zombiequeen` (complete = `^zombiequeen_complete` = 15) |
| quest points | 2 |
| journal title | ? |

## Requirements found in code

- `stat(agility) < 32` in `[label,zombiequeen_enter_fissure]` (quests/quest_zombiequeen/scripts/quest_zombiequeen.rs2)
- `stat(agility) < 15` in `[oploc1,zqclimbingrocks]` (quests/quest_zombiequeen/scripts/quest_zombiequeen.rs2)
- `stat(hitpoints) < 15` in `[opheld5,zqcrystal]` (quests/quest_zombiequeen/scripts/quest_zombiequeen.rs2)
- `stat(prayer) < 10` in `[opheld1,zqcrystal]` (quests/quest_zombiequeen/scripts/quest_zombiequeen.rs2)
- `stat(crafting) < 15` in `[label,craft_ivorybeads]` (quests/quest_zombiequeen/scripts/quest_zombiequeen.rs2)
- `stat(crafting) < 16` in `[opheldu,zqbonebeads]` (quests/quest_zombiequeen/scripts/quest_zombiequeen.rs2)
- `stat(crafting) < 20` in `[opheldu,zqboneshard]` (quests/quest_zombiequeen/scripts/quest_zombiequeen.rs2)
- reads other quests' progress: [junglepotion](junglepotion.md) (often a prerequisite; check the journal)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`always`**

- Shilo Village

**`%zombiequeen >= ^zombiequeen_complete [15]`**

- I discovered Shilo Village was being overrun by zombies from Rashiliyia the 'Queen of the Dead'. To save Shilo village I need to stop Rashiliyia from completing her evil plans. I searched the dolmen in Rashiliyia's tomb and I found Rashiliyia's remains.
- I took the remains to the tomb of her son Bervirius so that they could be together in the afterlife. This seemed to break the curse and free Rashiliyia and Shilo Village is no longer under attack from Zombies.
- I can now get access to all the features of Shilo Village.
- QUEST COMPLETE!

**`%zombiequeen = ^zombiequeen_not_started [0]`**

- I can start this quest by speaking to Mosol Rei deep in the unexplored jungles of Southern Karamja.
- To start this quest I need to complete the following:-
- Jungle Potion
- To complete this quest I'll need the following:-
- Level 20 Crafting
- Level 32 Agility
- I also need to be able to defeat a level 86 Monster.
- I spoke to Mosol Rei in South Karamja, and have agreed to help his village. He gave me a 'Wampum belt'. I took the belt to Trufitus in Tai Bwo Wannai.
- After speaking to Trufitus I found that there is a legend about a place called Ah Za Rhoon that may contain the key to defeating Rashiliyia and the zombies invading Shilo Village.

**`(%zombiequeen = ^zombiequeen_started [1]) \| (%zombiequeen = ^zombiequeen_found_mound [2])`**

- I need to find the location of 'Ah Za Rhoon'.

**`%zombiequeen = ^zombiequeen_searched_mound [3]`**

- I've found a mound of earth in the jungle which seems curious.
- I've found a mound of earth in the jungle which seems curious. I've used a spade to excavate the mound of earth.

**`%zombiequeen = ^zombiequeen_dug_mound [4]`**

- After using the spade on the mound of earth I hit granite and discovered a dark fissure.
- After using the spade on the mound of earth I hit granite and discovered a dark fissure. I illuminated the fissure and saw it was a long way down.

**`%zombiequeen = ^zombiequeen_lit_mound [5]`**

- I need to find the entrance to Ah Za Rhoon, perhaps this fissure could be the way in?
- I attached a rope to the start of the fissure.

**`%zombiequeen = ^zombiequeen_roped_mound [6]`**

- I need to find Ah Za Rhoon, perhaps this rope down this fissure will give me some clues as to where it is.
- I climbed down the rope into some sort of underground cavern system, I need to identify this place.

**`(%zombiequeen >= ^zombiequeen_entered_ah_za_rhoon [7]) & (testbit(%zq_map_mechanisms, ^zq_used_dolmen_paper [2]) = ^false [0])`**

- The cavern system I found might be Ah Za Rhoon, if I could identify the cavern it would help a lot.
- Trufitus identified the plaque as coming from Ah Za Rhoon.
- The plaque also mentioned something about Zadimus.
- I've found a plaque which might be worth researching.
- Perhaps Trufitus can give me a hand with this?
- I've read the tattered scroll, it gives details about Bervirius who was Rashiliyia's son.
- I've found a tattered scroll behind a hidden bookcase this may help me to uncover some history of Rashiliyia.
- I read the crumpled scroll, it said that Rashiliyia attacked people, it also said something about a ward.
- I've found a crumbled scroll in a sack, this might help me to uncover some history of Rashiliyia.
- I buried Zadimus' remains and got a bone shard.
- I've discovered the grisly remains of some poor soul.
- I'm pretty sure that the cavern accessed by the fissure is the destroyed temple of Ah Za Rhoon. While in Ah Za
- Rhoon I found a scroll which gave details of Bervirius and where he was buried. I found his tomb on Cairn isle.

**`(testbit(%zq_map_mechanisms, ^zq_used_dolmen_paper [2]) = ^true [1]) & (testbit(%zq_map_mechanisms, ^zq_found_door [4]) = ^false [0])`**

- I should check this place out for possible clues about Rashiliyia and her final resting place.
- I searched the dolmen in Bervirius tomb and found a crystal, some notes and a bone sword pommel. These items may help me to locate Rashiliyia's Tomb.
- I need to look for Rashiliyia's final resting place perhaps then I can find a way to stop her reign of terror.

**`(%zombiequeen < ^zombiequeen_unlocked_rashliyia_tomb [10]) & (testbit(%zq_map_mechanisms, ^zq_found_door [4]) = ^true [1])`**

- I should check this place out for possible clues about
- Rashiliyia and her final resting place.
- I've found a door in the jungle to the North of Ah Za Rhoon which I cannot get past. The lock is made out of bone!
- If this is Rashiliyia's final resting place I'll probably need to find a suitable key to get in.
- I've found a door in the jungle to the North of Ah Za Rhoon which I cannot get past. The lock is made out of bone! I made a bone key from the bone shard that Zadimus gave me and I managed to get past the door.

**`%zombiequeen = ^zombiequeen_unlocked_rashliyia_tomb [10]`**

- If this is Rashiliyia's final resting place I'd better search it thoroughly and see if I can find her remains.
- I've made a necklace which I've named 'Beads of the dead', hopefully these will protect me from Rashiliyia

**`%zombiequeen <= ^zombiequeen_entered_with_beads [11]`**

- I've found a door with skeletal carvings in it, in some places the door has recesses where bones should be.
- I've placed one bone in one of the recesses.
- There are two recesses left.
- I've placed two bones in the door recesses.
- There is one recess left.
- I found a door with skeletal carvings, some places in the door had recesses. I've placed three bones in each of the recesses this seemed to unlock the door.

**`%zombiequeen = ^zombiequeen_unlocked_tombdoor [12]`**

- When I investigated the Dolmen in Rashiliya's Tomb room a
- Zombie Nazastarool attacked me. I managed to slay the
- Nazastarool.
- Zombie Nazastarool attacked me which I slayed. A skeletal
- Nazastarool appeared after this but I managed to slay this guardian too.
- Nazastarool appeared after this but I managed to slay this guardian too. The third and final guardian was a ghostly
- Nazastarool and after an epic battle, I defeated it.
- I need to find Rashiliya's remains so that I can put her spirit to rest.
- The third and final guardian was a ghostly Nazastarool and after an epic battle, I defeated it.

**`inv_total(inv, zqcorpse) > 0`**

- I searched the dolmen in Rashiliyia's tomb and I found
- Rashiliyia's remains.
- I have Rashiliyia's remains. I need to find a way to put her spirit to rest.

**`otherwise`**

- (no new text)

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^zombiequeen_not_started` | 0 |
| `^zombiequeen_started` | 1 |
| `^zombiequeen_found_mound` | 2 |
| `^zombiequeen_searched_mound` | 3 |
| `^zombiequeen_dug_mound` | 4 |
| `^zombiequeen_lit_mound` | 5 |
| `^zombiequeen_roped_mound` | 6 |
| `^zombiequeen_entered_ah_za_rhoon` | 7 |
| `^zombiequeen_left_ah_za_rhoon` | 8 |
| `^zombiequeen_entered_tomb_bervirius` | 9 |
| `^zombiequeen_unlocked_rashliyia_tomb` | 10 |
| `^zombiequeen_entered_with_beads` | 11 |
| `^zombiequeen_unlocked_tombdoor` | 12 |
| `^zombiequeen_retrieved_corpse` | 14 |
| `^zombiequeen_complete_spoken_trufitus1` | 16 |
| `^zombiequeen_complete_spoken_trufitus2` | 17 |
| `^zq_used_table_logs` | 0 |
| `^zq_deciphered_plaque` | 1 |
| `^zq_used_dolmen_paper` | 2 |
| `^zq_always_crystal` | 3 |
| `^zq_found_door` | 4 |
| `^zq_read_tattered_scroll` | 5 |
| `^zq_read_crumpled_scroll` | 6 |
| `^zq_defeated_nazastarool1` | 9 |
| `^zq_defeated_nazastarool2` | 10 |
| `^zq_defeated_nazastarool3` | 11 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `zqzombiequeen` | Rashiliyia | hide | not placed in maps (script-spawned) |
| `mosol_rei` | Mosol Rei | hide | 48 tiles from Kharazi Jungle (2883,2951) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `shilo_brokencart` | Broken cart | 43 tiles from Kharazi Jungle (2877,2951) ×1 |
| `zqquest_hidytree` | Palm tree | 775 tiles from Agility Training Area (2531,4564) ×2; 64 tiles from Karamja (2915,3092) ×1; +1 more places |
| `hillsideexitclosedl` | Tomb exit | 94 tiles from Ship Yard (underground) (2929,9527) ×1 |
| `hillsideexitclosedr` | Tomb exit | 95 tiles from Ship Yard (underground) (2928,9527) ×1 |
| `zombiequeengateclosedl` | Ancient metal gate | 86 tiles from Ship Yard (underground) (2928,9516) ×1 |
| `zombiequeengateclosedr` | Ancient metal gate | 86 tiles from Ship Yard (underground) (2929,9516) ×1 |
| `ahzarhoon_entrance` | Mound of earth | 73 tiles from Shilo Village (2921,2999) ×1 |
| `ahzarhoon_entrance_fissure` | Fissure | script-spawned or not placed |
| `ahzarhoon_entrance_fissure_withrope` | Fissure | script-spawned or not placed |
| `zqclimbingrocks` | Rocks | Cairn Isle (2792,2978) ×6 |
| `zqrocks` | Well stacked rocks | Cairn Isle (2762,2990) ×1 |
| `zqtableraft` | Smashed table | 47 tiles from Shilo Village (underground) (2896,9377) ×1 |
| `zqsecretstone` | Strange looking stone | 52 tiles from Shilo Village (underground) (2901,9379) ×1 |
| `secretrubble` | Cave in | 40 tiles from Shilo Village (underground) (2887,9373) ×1; 58 tiles from Kharazi Jungle (underground) (2886,9283) ×1 |
| `secretrubblebook` | Loose rocks | 41 tiles from Kharazi Jungle (underground) (2885,9317) ×1 |
| `zqsacks` | Old sacks | 102 tiles from Kharazi Jungle (underground) (2939,9285) ×1 |
| `zqgallows` | Ancient gallows | 90 tiles from Kharazi Jungle (underground) (2934,9325) ×1 |
| `zqwaterfallrocks` | Waterfall rocks | 98 tiles from Shilo Village (underground) (2940,9349) ×1; 96 tiles from Shilo Village (underground) (2940,9353) ×1 |
| `zqdolmen` | Tomb dolmen | Cairn Isle (underground) (2766,9364) ×1 |
| `zqhandholds` | Climbing rocks | Cairn Isle (underground) (2765,9376) ×1 |
| `zq_rashrocks` | Rocks | 84 tiles from Ship Yard (underground) (2927,9511) ×7; 86 tiles from Ship Yard (underground) (2927,9514) ×2; +2 more places |
| `zqrashdolmen` | Tomb dolmen | 42 tiles from Karamja (underground) (2892,9487) ×1; 55 tiles from Karamja (underground) (2892,9504) ×1 |

## Items the quest checks for or takes

- Bones (`bones`): taken, up to 1 at once
- Bronze wire (`bronzecraftwire`): taken, up to 1 at once
- Papyrus (`papyrus`): taken, up to 1 at once
- Rope (`rope`): taken, up to 1 at once
- Tattered scroll (`zqberviriusscroll`): taken, up to 1 at once
- Bervirius notes (`zqberviriusscroll2`): taken, up to 1 at once
- Sword pommel (`zqbevsword`): taken, up to 1 at once
- Bone beads (`zqbonebeads`): taken, up to 1 at once
- Bone key (`zqbonekey`): taken, up to 1 at once
- Bone shard (`zqboneshard`): taken, up to 1 at once
- Rashiliya corpse (`zqcorpse`): taken, up to 1 at once
- Locating crystal (`zqcrystal`): taken, up to 1 at once
- Beads of the dead (`zqdeadbeads`): taken, up to 1 at once
- Stone-plaque (`zqplaque`): taken, up to 1 at once
- Crumpled scroll (`zqrashiliyiascroll`): taken, up to 1 at once
- Zadimus corpse (`zqzadimusbones`): taken, up to 1 at once

## Rewards (quest-complete block)

- 3875 crafting xp

## Other xp given during the quest

- 3 agility in `[label,zombiequeen_enter_fissure]`
- 1 agility in `[oploc1,zqclimbingrocks]`
- 0 agility in `[oploc1,zqclimbingrocks]`
- 0 agility in `[oploc1,zqclimbingrocks]`
- 10 agility in `[timer,cairn_island_bridge]`
- 0.5 crafting in `[oploc2,zqtableraft]`
- 3 crafting in `[oploc2,zqtableraft]`
- 1.5 agility in `[oploc2,secretrubblebook]`
- 0.5 agility in `[oploc2,zqwaterfallrocks]`
- 0.5 agility in `[oploc2,zqwaterfallrocks]`
- 4 crafting in `[label,craft_ivorybeads]`
- 3 crafting in `[opheldu,zqbonebeads]`
- 3 crafting in `[opheldu,zqboneshard]`
- 1 agility in `[oploc1,zq_rashrocks]`
- 1 agility in `[oploc1,zq_rashrocks]`

