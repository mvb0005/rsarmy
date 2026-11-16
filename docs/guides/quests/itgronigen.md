# Observatory Quest

> Generated from `quests/quest_itgronigen` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%itgronigen` (complete = `^itgronigen_complete` = 7) |
| quest points | 2 |
| journal title | Observatory Quest |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%itgronigen = ^itgronigen_not_started [0]`**

- I can start this quest by talking to the professor, in the Observatory reception, south-west of Ardougne.
- I can start this quest by talking to the professor, in the
- Observatory reception, south-west of Ardougne.

**`%itgronigen = ^itgronigen_started [1]`**

- Seems the observatory telescope needs repairing, due to the nearby goblins. The professor wants me to help by getting the following, with the help of his assistant:
- 3 wooden planks

**`%itgronigen = ^itgronigen_given_planks [2]`**

- 1 bronze bar

**`%itgronigen = ^itgronigen_given_bronze [3]`**

- 1 molten glass

**`%itgronigen = ^itgronigen_given_glass [4]`**

- 1 lens mould

**`%itgronigen = ^itgronigen_given_mould [5]`**

- The professor was pleased to have all the pieces needed to fix the telescope. Apparently, the professor's last attempt at Crafting ended in disaster. So, he wants me to create the lens by using the molten glass with the mould.
- Fine by me!

**`%itgronigen = ^itgronigen_sent_telescope [6]`**

- The professor has gone ahead to the Observatory. He wants me to meet him there by travelling through the dungeon below it.
- The professor has eagerly gone ahead to the Observatory.
- He wants me to meet him there by travelling through the dungeon below it. I hope I get to look through the telescope!
- QUEST COMPLETE!

**`%itgronigen < ^itgronigen_claimed_wine [8]`**

- I should probably see what the assistant thinks of all this.
- He should be pleased.

**`otherwise`**

- I had a word with the professor's assistant and he gave me some wine! What a pleasant chap. He also mentioned about
- Scorpius and a grave - most cryptic indeed!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^itgronigen_not_started` | 0 |
| `^itgronigen_started` | 1 |
| `^itgronigen_given_planks` | 2 |
| `^itgronigen_given_bronze` | 3 |
| `^itgronigen_given_glass` | 4 |
| `^itgronigen_given_mould` | 5 |
| `^itgronigen_sent_telescope` | 6 |
| `^itgronigen_claimed_wine` | 8 |
| `^sign_capricorn` | 0 |
| `^sign_virgo` | 1 |
| `^sign_libra` | 2 |
| `^sign_aquarius` | 3 |
| `^sign_scorpio` | 4 |
| `^sign_leo` | 5 |
| `^sign_aries` | 6 |
| `^sign_sagittarius` | 7 |
| `^sign_gemini` | 8 |
| `^sign_pisces` | 9 |
| `^sign_taurus` | 10 |
| `^sign_cancer` | 11 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `goblin_guard` | Goblin guard | 42 | 67 tiles from Castle Wars (due Dec-2004) (underground) (2391,9458) ×1 |
| `observatory_professor` | Observatory professor | hide | Observatory (2438,3186) ×1 |
| `observatory_professor2` | Observatory professor | hide | Observatory (2439,3160) ×1 |
| `zamorakghost` | Ghost | 24 | 58 tiles from Battlefield (2464,3223) ×2; 62 tiles from Battlefield (2460,3223) ×1; 55 tiles from Battlefield (2468,3221) ×1; 53 tiles from Battlefield (2469,3226) ×1; +1 more places |
| `observatory_assistant` | Observatory assistant | hide | Observatory (2442,3189) ×1 |
| `spirit_of_scorpius` | Spirit of Scorpius | hide | 57 tiles from Battlefield (2465,3227) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `scorpiusgrave` | Grave of Scorpius | 60 tiles from Battlefield (2462,3227) ×1 |
| `obs_dungeonladderdown` | Ladder | 40 tiles from Observatory (2444,3191) ×1 |
| `loc_2188` | Ladder | 52 tiles from Castle Wars (due Dec-2004) (underground) (2420,9460) ×1 |
| `loc_2189` | Ladder | 72 tiles from Castle Wars (due Dec-2004) (underground) (2423,9439) ×1 |
| `domeladderdown` | Ladder | Observatory (2440,3164) ×1 |
| `shutdungeonchest` | Chest | 96 tiles from Castle Wars (due Dec-2004) (underground) (2390,9424) ×1; 54 tiles from Castle Wars (due Dec-2004) (underground) (2397,9469) ×1; +4 more places |
| `loc_2192` | Chest | 67 tiles from Castle Wars (due Dec-2004) (underground) (2412,9447) ×1 |
| `loc_2193` | Chest | 93 tiles from Castle Wars (due Dec-2004) (underground) (2374,9438) ×1; 73 tiles from Castle Wars (due Dec-2004) (underground) (2376,9464) ×1 |
| `loc_2197` | Chest | 92 tiles from Castle Wars (due Dec-2004) (underground) (2428,9419) ×1 |
| `opendungeonchest` | Chest | script-spawned or not placed |
| `loc_2195` | Chest | script-spawned or not placed |
| `loc_2196` | Chest | script-spawned or not placed |
| `loc_2198` | Chest | script-spawned or not placed |
| `telescope` | Telescope | Observatory (2440,3157) ×1 |
| `loc_2212` | Sack | 71 tiles from Castle Wars (due Dec-2004) (underground) (2389,9454) ×1 |

## Items the quest checks for or takes

- Unholy symbol (`blessedsnake`): checked
- Bronze bar (`bronze_bar`): taken, up to 1 at once
- Keep key (`keep_key`): taken, up to 1 at once
- Lens (`lens`): taken, up to 1 at once
- Lens mould (`lens_mould`): taken, up to 1 at once
- Molten glass (`molten_glass`): taken, up to 1 at once
- Unpowered symbol (`stringsnake`): taken, up to 1 at once
- Unholy mould (`unholy_symbol_mould`): checked
- Plank (`woodplank`): taken, up to 3 at once

## Rewards (quest-complete block)

- see journal; rewards are given outside the complete block

## Other xp given during the quest

- 875 strength in `[label,constellation_reward]`
- 875 defence in `[label,constellation_reward]`
- 875 hitpoints in `[label,constellation_reward]`
- 875 attack in `[label,constellation_reward]`
- 2250 crafting in `[label,constellation_reward]`

