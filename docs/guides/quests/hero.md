# Hero's Quest

> Generated from `quests/quest_hero` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%heroquest` (complete = `^hero_complete` = 15) |
| quest points | 1 |
| journal title | ? |

## Requirements found in code

- reads other quests' progress: [zanaris](zanaris.md), [dragon](dragon.md), [blackarmgang](blackarmgang.md), [arthur](arthur.md) (often a prerequisite; check the journal)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`always`**

- Heroes' Quest

**`%heroquest > ^hero_blackarm_obtained_armband [13]`**

- I gave Achietties an Entranan firebird feather, a cooked lava eel from a dangerous fishing spot and (after some difficulty) a master thief's armband, and proved myself worthy of entrance to the Heroes' Guild.
- QUEST COMPLETE!

**`%heroquest = ^hero_not_started [0]`**

- I can start this quest by speaking to Achietties at the entrance to the Heroes' Guild in Burthorpe.
- Achietties will let me into the Heroes' Guild if I can get:

**`~obj_gettotal(hot_feather) > 0`**

- 1) An Entranan firebird feather - I now have one!
- The high priest on Entrana confirmed that a firebird exists on their island. I needed to equip ice gloves (from the
- Ice Queen within White Wolf Mountain) to pick up the feather from the firebird I defeated on Entrana.

**`otherwise`**

- 1) An Entranan firebird feather.
- The high priest of Entrana confirmed that a firebird exists on their island and I obtained ice gloves from the Ice Queen within White Wolf Mountain to pick up the feather.
- I need to defeat the firebird on Entrana and retrieve an Entranan firebird feather with the ice gloves equipped.
- I should check if anyone important on Entrana knows where I can find an Entrana firebird.

**`~obj_gettotal(lava_eel) > 0`**

- 2) A cooked lava eel - I now have one!
- Gerrant, the fishing shop owner in Port Sarim, told me I'll need a lava-proof fishing rod. I can make this oily fishing rod by covering an ordinary fishing rod with fire-proof blamish oil. To make the oil he gave me a jar of blamish slime to mix with harralander and water.
- I oiled a fishing rod and used it to catch a lava eel.

**`otherwise`**

- 2) A cooked lava eel.
- I now have a raw lava eel, but I need to cook it.
- I can catch a lava eel with my oily fishing rod.
- I can make an oily fishing rod with Gerrant's slime.
- I should speak to a fishing expert.

**`~obj_gettotal(master_thief_armband) > 0`**

- 3) A master thief's armband - I now have one!

**`otherwise`**

- 3) A master thief's armband.

**`%heroquest = ^hero_blackarm_obtained_armband [13]`**

- I spoke to Katrine about the master thief's armband. She told me I can get one by stealing one of Pete's candlesticks.
- I used the Black Arm password to enter the Brimhaven Black
- Arm hideout, south-east of the Shrimp and Parrot.
- Trobert, the Brimhaven Black Arm leader, told me that the key to the treasure room is carried by Grip, Scarface Pete's head guard. He provided me with the ID papers of Grip's new deputy, a deserter from the Black Knight's Fortress.
- I managed to pass myself off as Hartigen the Black
- Knight and enter Scarface Pete's mansion.
- I presented myself to Grip, who has the key to the treasure room.
- With the help of a Phoenix Gang member who killed Grip for me, I managed to get a candlestick from the chest in the treasure room of Scarface Pete's mansion.
- I gave Scarface Pete's candlestick to Katrine, and in reward she gave me a master thief's armband.

**`%heroquest = ^hero_phoenix_obtained_armband [6]`**

- I spoke to Straven about the Master Thieves Armband.
- Then I told Alfonse the password 'Gherkin'.
- Charlie told me about a secret door into Scarface Pete's hideout, but he couldn't find a way of getting through it.
- A rival gang member collected a candlestick for me after I killed Grip and got the Treasure Room key for them.
- I gave Straven Scarface Pete's candlestick, and in reward he gave me a Master Thieves Armband to prove my skills.

**`otherwise`**

- I worked with the Phoenix Gang when I was searching for the
- Shield of Arrav. I should visit their hideout, maybe they can help me.
- He told me that I can get one by stealing Pete's Candlestick
- I should use the password he gave me at Brimhaven
- He said I should speak to Charlie round the back
- Maybe another player can help me get through this door?
- As soon as they have given me my candlestick I should head back to Varrock and give it to Straven for my reward
- Katrine (the leader of the Black Arm Gang in south-west
- Varrock) can help me.
- I should say the password she gave me at the Black
- Arm hideout in Brimhaven. It's located south-east of the Shrimp and Parrot.
- I should speak to other gang members in the hideout for help.
- I need to disguise myself as Hartigen the Black Knight in order to get inside Scarface Pete's mansion.
- Now I need to present myself to Grip, the head guard.
- I can move around the hideout, but now I need Grip's key to get into the treasure room and get the candlestick.
- Maybe another player can help me discreetly defeat Grip?
- After rewarding the player who assisted me, I should take the Pete's candlestick to Katrine for my master thief's armband.
- I have all required items. I should give them to Achietties at the entrance to the Heroes' Guild in Burthorpe.

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^hero_not_started` | 0 |
| `^hero_started` | 1 |
| `^hero_phoenix_gangmember_spoken` | 2 |
| `^hero_phoenix_talked_alfonse` | 3 |
| `^hero_phoenix_talked_charlie` | 4 |
| `^hero_phoenix_killed_grip` | 5 |
| `^hero_phoenix_obtained_armband` | 6 |
| `^hero_blackarm_gangmember_spoken` | 7 |
| `^hero_blackarm_hq_door_unlocked` | 8 |
| `^hero_blackarm_id_papers_obtained` | 9 |
| `^hero_blackarm_mansion_unlocked` | 10 |
| `^hero_blackarm_id_papers_given` | 11 |
| `^hero_blackarm_looted_chest` | 12 |
| `^hero_blackarm_obtained_armband` | 13 |
| `^grip_stage_first_talk` | 1 |
| `^grip_stage_asked_duties` | 2 |
| `^grip_stage_asked_treasure` | 3 |
| `^hero_required_questpoints` | 55 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `charlie_the_cook` | Charlie the cook | hide | Brimhaven (2790,3191) ×1 |
| `grubor` | Grubor | hide | Agility Arena (2812,3171) ×1 |
| `garv` | Garv | hide | Brimhaven (2776,3186) ×1 |
| `trobert` | Trobert | hide | Agility Arena (2806,3174) ×1 |
| `grip` | Grip | 22 | Brimhaven (2774,3192) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `grubordoor` | Door | Agility Arena (2811,3170) ×1 |
| `garvdoor` | Door | Brimhaven (2774,3187) ×1 |
| `gripcbshut` | Cupboard | Brimhaven (2775,3196) ×1 |
| `gripcbopen` | Cupboard | script-spawned or not placed |
| `pete_sidedoor` | Door | Brimhaven (2781,3197) ×1 |
| `pete_treasuredoor` | Door | Brimhaven (2764,3197) ×1 |
| `shutcandlechest` | Chest | Brimhaven (2766,3199) ×1 |
| `opencandlechest` | Chest | script-spawned or not placed |
| `herokitchendoor` | Door | Brimhaven (2788,3189) ×1 |
| `herokitchenpanel` | Wall | Brimhaven (2787,3190) ×1 |

## Items the quest checks for or takes

- Id papers (`id_papers`): taken, up to 1 at once

## Rewards (quest-complete block)

- 3075 attack xp
- 3075 defence xp
- 3075 strength xp
- 3075 hitpoints xp
- 2075 ranged xp
- 2725 fishing xp
- 2825 cooking xp
- 1575 woodcutting xp
- 1575 firemaking xp
- 2275 smithing xp
- 2575 mining xp
- 1325 herblore xp

