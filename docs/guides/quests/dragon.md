# Dragon Slayer

> Generated from `quests/quest_dragon` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%dragonquest` (complete = `^dragon_complete` = 10) |
| quest points | 2 |
| journal title | Dragon Slayer |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%dragonquest = ^quest_dragon_not_started [0]`**

- I can start this quest by speaking to the Guildmaster in the Champions' Guild, south-west of Varrock.
- I will need to be able to defeat a level 83 dragon.
- To enter the Champions' Guild I need 32 Quest Points.
- The Guildmaster of the Champions' Guild said his friend
- Oziach could help me with a Rune Plate mail body.

**`%dragonquest > ^quest_dragon_spoken_to_guildmaster [1]`**

- Oziach will sell me Rune Plate Mail if I can prove myself worthy by killing the Dragon Elvarg who lives on Crandor

**`%dragonquest = ^quest_dragon_spoken_to_guildmaster [1]`**

- I should speak to Oziach, who lives by the cliffs to the west of Edgeville.

**`%dragonquest = ^quest_dragon_spoken_to_oziach [2]`**

- I should return to Oziach for more detailed instructions.
- To defeat the dragon I will need to find a map to
- Crandor, a ship, a captain to take me there and some kind of protection against the dragon's breath.
- I should see if there is a ship for sale in Port Sarim.

**`%dragonquest = ^quest_dragon_bought_ship [3]`**

- I bought a ship in Port Sarim called the Lady Lumbridge.
- I still need to find a captain for my ship.

**`%dragonquest = ^quest_dragon_repaired_ship [7]`**

- (no new text)

**`%dragonquest = ^quest_dragon_ned_given_map [8]`**

- Captain Ned from Draynor Village has agreed to sail the ship to Crandor for me.
- Now I should go to my ship in Port Sarim and set sail for
- Crandor!

**`%dragonquest = ^quest_dragon_sailed_to_crandor [9]`**

- Now that I have found the secret passage leading from
- Karamja to Crandor I don't need to worry about having a seaworthy ship or a captain fit to sail it anymore.
- Now all I need to do is kill the dragon!

**`%dragonquest >= ^dragon_complete [10]`**

- Oziach would sell me Rune Plate Mail if I could prove myself worthy by killing the Dragon Elvarg who lives on Crandor
- I now had all three pieces of the map to Crandor
- I successfully got the first map piece from Melzar's Maze.
- I retrieved the second map piece from the Dwarven Mines.
- I got the third map piece from a Goblin called Wormbrain.
- Captain Ned from Draynor Village had agreed to sail the ship to Crandor for me.
- My ship crash landed on Crandor, but luckily for me after defeating Elvarg I could use the secret passage leading to
- Karamja and make my way back home triumphant.
- Now I had proved myself worthy by killing Elvarg, Oziach agreed to sell me Rune Plate, the armour of heroes!
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^quest_dragon_not_started` | 0 |
| `^quest_dragon_spoken_to_guildmaster` | 1 |
| `^quest_dragon_spoken_to_oziach` | 2 |
| `^quest_dragon_bought_ship` | 3 |
| `^quest_dragon_repaired_ship` | 7 |
| `^quest_dragon_ned_given_map` | 8 |
| `^quest_dragon_sailed_to_crandor` | 9 |
| `^quest_dragon_knows_about_oracle` | 1 |
| `^quest_dragon_has_spoken_to_oracle` | 2 |
| `^quest_dragon_gone_through_oracle_door` | 3 |
| `^quest_dragon_knows_about_shield` | 1 |
| `^quest_dragon_knows_about_goblin` | 1 |
| `^crandor_tele_coord` | 0_44_50_35_35 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `wormbrain` | Wormbrain | 2 | 48 tiles from Port Sarim (3014,3186) ×1 |
| `dragonslayer_ned` | Ned | hide | Port Sarim (underground) (floor 3) (3046,9640) ×1; Crandor (2854,3235) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `dragonshipgangplank_on` | Gangplank | Port Sarim (floor 1) (3047,3205) ×1 |
| `dragonshipgangplank_off` | Gangplank | Port Sarim (floor 1) (3047,3206) ×1 |
| `dragonshipladdertop` | Ladder | Port Sarim (floor 1) (3049,3208) ×1 |
| `dragonshipladder` | Ladder | Port Sarim (underground) (floor 1) (3048,9640) ×1; Port Sarim (underground) (floor 2) (3048,9640) ×1; +1 more places |
| `shiphole` | Hole | Port Sarim (underground) (floor 1) (3047,9639) ×1 |
| `dragonshipladdertop2` | Ladder | Crandor (floor 1) (2848,3235) ×1 |
| `crandor_rock_opening` | Rock opening | Crandor (2833,3255) ×1 |
| `crandor_climbing_rope` | Climbing rope | Crandor (underground) (2833,9657) ×1 |
| `dragonsecretdoor` | Wall | Agility Arena (underground) (2836,9600) ×1 |
| `elvarg_gate_right` | Gate | Crandor (underground) (2847,9636) ×1 |
| `elvarg_gate_left` | Gate | Crandor (underground) (2847,9637) ×1 |
| `dragon_slayer_magic_door` | Door | Barbarian Village (underground) (3051,9840) ×1 |
| `oraclechestshut` | Chest | Barbarian Village (underground) (3057,9841) ×1 |
| `oraclechestopen` | Chest | script-spawned or not placed |
| `melzardoor` | Door | Melzar's Maze (2941,3248) ×1 |
| `funexit` | Door | Melzar's Maze (underground) (2924,9654) ×3; Melzar's Maze (2938,3252) ×1 |
| `ladder_broken` | Ladder | Melzar's Maze (floor 1) (2929,3245) ×6; Melzar's Maze (2925,3258) ×3; +6 more places |
| `funladdertop` | Ladder | Melzar's Maze (2932,3240) ×1 |
| `reddoor` | Door | Melzar's Maze (2926,3244) ×3 |
| `orangedoor` | Door | Melzar's Maze (floor 1) (2931,3247) ×4 |
| `yellowdoor` | Door | Melzar's Maze (floor 2) (2924,3249) ×4 |
| `bluedoor` | Door | Melzar's Maze (underground) (2931,9643) ×1 |
| `magentadoor` | Door | Melzar's Maze (underground) (2929,9652) ×1 |
| `greendoor` | Door | Melzar's Maze (underground) (2936,9655) ×1 |
| `funchestshut` | Chest | Melzar's Maze (underground) (2935,9657) ×1 |
| `funchestopen` | Chest | script-spawned or not placed |

## Items the quest checks for or takes

- Dragonfire shield (`antidragonbreathshield`): checked
- Unfired bowl (`bowl_unfired`): taken, up to 1 at once
- Coins (`coins`): taken, up to 10000 at once
- Crandor map (`dragonmap`): checked
- Hammer (`hammer`): checked
- Lobster pot (`lobster_pot`): taken, up to 1 at once
- Map part (`mappart1`): taken, up to 1 at once
- Map part (`mappart2`): taken, up to 1 at once
- Map part (`mappart3`): taken, up to 1 at once
- Nails (`nails`): taken, up to 4 at once
- Silk (`silk`): taken, up to 1 at once
- Wizard's mind bomb (`wizards_mind_bomb`): taken, up to 1 at once
- Plank (`woodplank`): taken, up to 1 at once

## Rewards (quest-complete block)

- 18650 strength xp
- 18650 defence xp

