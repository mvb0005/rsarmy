# Fight Arena

> Generated from `quests/quest_arena` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%arenaquest` (complete = `^arena_complete` = 14) |
| quest points | 2 |
| journal title | Fight Arena |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%arenaquest = ^arena_not_started [0]`**

- I can start this quest by speaking to Lady Servil just
- North-West of the Khazard Port.
- I must be able to defeat a level 137 enemy.

**`%arenaquest = ^arena_started [1]`**

- I encountered a distraught Lady Servil who said that her son and husband have been kidnapped by the evil General
- Khazard, and are being forced to fight in his Fight Arena.
- I should go to the Fight Arena and try to find her family.

**`%arenaquest = ^arena_obtained_armour [2]`**

- I headed to the Arena to try and find Lady Servil's son and husband, but the guards wouldn't let me into the building.
- Luckily I found some Khazard armour in a chest in a building on the north-east edge of the town.

**`%arenaquest = ^arena_spoken_drunkguard [3]`**

- Luckily I found some Khazard armour in a chest in a building on the north-east edge of the town. I used it to disguise myself as a guard so I could look around.
- One of the guards told me that he really likes Khali Brew.

**`%arenaquest = ^arena_given_khali_brew [5]`**

- After plying one of the guards with some Khali Brew I was able to steal his keys.
- Now I've got the keys I should try to rescue Lady Servil's family.

**`%arenaquest = ^arena_entered_ogre_fight [6]`**

- Jeremy told me that his father had been taken to fight in the Fight Arena. We went to the arena to save him.
- I need to protect Jeremy and his father from a huge
- Ogre.

**`%arenaquest = ^arena_defeated_ogre [8]`**

- I had to fight a large Ogre to stop it killing Sir Servil.
- I should talk to Jeremy in the Fight Arena!

**`%arenaquest = ^arena_sent_jail [9]`**

- I had to fight a large Ogre to stop it killing Sir Servil. When
- I'd defeated it, General Khazard had me locked up.
- I'm going to have to fight in the Arena!

**`%arenaquest = ^arena_defeated_scorpion [10]`**

- I was led to the Fight Arena and forced to fight a collossal
- Scorpion.
- After I'd defeated the Scorpion, General Khazard ordered me to fight his pet, Bouncer.

**`%arenaquest = ^arena_defeated_bouncer [11]`**

- I defeated a giant Scorpion and a monstrous dog in the
- Fight Arena.
- General Khazard agreed to release the Servils, but he wants to kill me himself! I can stay to fight him, or I can run away.

**`%arenaquest = ^arena_freed_servils [12]`**

- General Khazard agreed to release the Servils. He challenged me to fight him, but I ran away.
- I should go and tell Lady Servil the good news.

**`%arenaquest = ^arena_defeated_genkhazard [13]`**

- General Khazard released the Servils, but he was so angry that I'd killed his pet that he came to fight me himself.
- General Khazard was a tough foe, but I eventually killed him.
- Now I should go and tell Lady Servil the good news.

**`%arenaquest = ^arena_complete [14]`**

- I then returned to Lady Servil and she thanked me for saving her family.
- QUEST COMPLETE!

**`%arenaquest = ^arena_complete_defeated_genkhazard [15]`**

- (no new text)

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^arena_not_started` | 0 |
| `^arena_started` | 1 |
| `^arena_obtained_armour` | 2 |
| `^arena_spoken_drunkguard` | 3 |
| `^arena_given_khali_brew` | 5 |
| `^arena_entered_ogre_fight` | 6 |
| `^arena_defeated_ogre` | 8 |
| `^arena_sent_jail` | 9 |
| `^arena_defeated_scorpion` | 10 |
| `^arena_defeated_bouncer` | 11 |
| `^arena_freed_servils` | 12 |
| `^arena_defeated_genkhazard` | 13 |
| `^arena_complete_defeated_genkhazard` | 15 |
| `^arena_lower_coord` | 0_40_49_21_15 |
| `^arena_upper_coord` | 0_40_49_46_35 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `hengrad` | Hengrad | hide | Fight Arena (2598,3142) ×1 |
| `general_khazard` | General Khazard | 112 | Fight Arena (2606,3154) ×1; Fight Arena (floor 2) (2610,3143) ×1 |
| `justin_servil` | Justin Servil | hide | Fight Arena (2601,3168) ×1 |
| `jeremy_servil` | Jeremy Servil | hide | Fight Arena (2616,3168) ×1 |
| `jeremy_servil_arena` | Jeremy Servil | hide | Fight Arena (2602,3154) ×1 |
| `arena_spectator` | Local | hide | Fight Arena (2583,3171) ×1 |
| `lady_servil` | Lady Servil | hide | 45 tiles from Tree Gnome Village (2566,3199) ×1 |
| `khazard_barman` | Khazard barman | hide | Fight Arena (2566,3140) ×1 |
| `arena_guard4` | Khazard Guard | 23 | Fight Arena (2564,3146) ×22 |
| `arena_guard3` | Khazard Guard | 23 | Fight Arena (2610,3193) ×1 |
| `arena_guard1` | Khazard Guard | 23 | Fight Arena (2584,3141) ×7; Fight Arena (floor 3) (2594,3162) ×1 |
| `arena_guard2` | Khazard Guard | 23 | Fight Arena (2615,3141) ×1; Fight Arena (floor 3) (2592,3163) ×1 |
| `fightslave_kelvin` | Kelvin | hide | Fight Arena (2589,3142) ×1 |
| `fightslave_joe` | Joe | hide | Fight Arena (2587,3142) ×1 |
| `fightslave` | Fightslave | hide | Fight Arena (2595,3142) ×3 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `arena_guard_chest_shut` | Chest | Fight Arena (2613,3189) ×1 |
| `arena_guard_chest_open` | Chest | script-spawned or not placed |
| `fightarena_door1` | Door | Fight Arena (2585,3141) ×2 |
| `arena_prisondoor` | Prison Door | Fight Arena (2589,3142) ×5 |
| `arena_jeremydoor` | Prison Door | Fight Arena (2617,3167) ×1 |
| `fightarena_door2` | Door | Fight Arena (2606,3152) ×1 |

## Items the quest checks for or takes

- Coins (`coins`): taken, up to 5 at once
- Khali brew (`khali_brew`): taken, up to 1 at once
- Khazard cell keys (`khazard_cellkeys`): checked
- Khazard helmet (`khazard_helmet`): checked
- Khazard armour (`khazard_platemail`): checked

## Rewards (quest-complete block)

- 12175 attack xp
- 2175 thieving xp
- 1000 × Coins

