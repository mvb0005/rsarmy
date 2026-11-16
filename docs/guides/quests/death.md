# Death Plateau

> Generated from `quests/quest_death` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%death_equiproom` (complete = `^death_complete` = 80) |
| quest points | 1 |
| journal title | Death Plateau |

## Requirements found in code

- reads other quests' progress: [troll](troll.md) (often a prerequisite; check the journal)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%death_equiproom = ^death_complete [80]`**

- I offered to help Denulth by finding another way up Death
- Plateau. I also needed to find the combination to the equipment room and unlock the door.
- The equipment room guard is staying at the local inn, the Toad and Chicken. The guard wouldn't talk to me!
- I bought the guard a drink and he seemed more helpful.
- I gambled with the guard until he ran out of money. He wrote me an IOU.
- It turned out the IOU was written on the back of the combination!
- I put the stone balls in the right places on the stone mechanism and unlocked the door.
- I found the sherpa's house. I gave Tenzing the ten loaves of bread, ten cooked trout and the Spiked boots. Tenzing has given me a map of the secret way. I checked the secret way and it is safe for the Imperial Guard to use.
- I have given Dunstan the certificate to prove that his son has been signed up for the Imperial Guard. Dunstan made me the Spiked boots.
- I gave Denulth the secret way map and the combination.
- Denulth gave me some Steel claws and trained me in attack.
- I'm now an honorary member of the Imperial Guard!
- QUEST COMPLETE!

**`%death_equiproom = ^death_not_started [0]`**

- I can start this quest by speaking to Denulth who is in his tent at the Imperial Guard camp in Burthorpe

**`~death_get_map = ^death_scouted_area [8]`**

- I have found another way up Death Plateau for Denulth.

**`otherwise`**

- I have offered to help Denulth by finding another way up
- Death Plateau.

**`%death_equiproom < ^death_unlocked_door [70]`**

- I also need to find the combination to the equipment room and unlock the door.

**`otherwise`**

- I have found the combination to the equipment room and unlocked the door.

**`%death_equiproom >= ^death_spoken_headservant2 [40]`**

- (no new text)

**`%death_equiproom = ^death_spoken_headservant2 [40]`**

- Eohric says to buy the guard a drink

**`%death_equiproom >= ^death_given_ale [50]`**

- (no new text)

**`%death_equiproom = ^death_spoken_harold [30]`**

- (no new text)

**`%death_equiproom = ^death_spoken_headservant [20]`**

- Eohric said that the equipment room guard is staying at the local inn, the Toad and Chicken

**`%death_equiproom >= ^death_given_iou [55]`**

- (no new text)

**`%death_equiproom >= ^death_found_combo [60]`**

- (no new text)

**`%death_equiproom >= ^death_unlocked_door [70]`**

- (no new text)

**`~death_get_map >= ^death_given_supplies [6]`**

- I found the sherpa's house. I gave Tenzing the ten loaves of bread, ten cooked trout and the Spiked boots.
- Tenzing has given me a map of the secret way. I checked the secret way and it is safe for the Imperial Guard to use.
- Tenzing has given me a map of the secret way.
- I need to check that the secret way is safe for the Imperial
- Guard to use.
- I should go and tell Denulth I've completed my mission.

**`~death_get_map >= ^death_spoken_tenzing [2]`**

- I found the sherpa's house.
- Tenzing will show me a secret way up Death Plateau if I get him some items:
- Ten loaves of bread.
- Ten cooked trout.
- Spiked boots.
- Tenzing gave me his climbing boots, I need to take them to
- Dunstan in Burthorpe for the spikes
- I have given Dunstan the certificate to prove that his son has been signed up for the Imperial Guard.
- I will need an Iron bar for the boots
- Dunstan will help me if I get his son signed up for the Imperial Guard. I will need an Iron bar for the boots
- Denulth gave me a certificate to prove that Dunstan's son has been signed up for the Imperial Guard.

**`~death_get_map = ^death_spoken_saba [1]`**

- Saba says that there is a sherpa living nearby that may know another way up Death Plateau.

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^death_not_started` | 0 |
| `^death_started` | 10 |
| `^death_spoken_headservant` | 20 |
| `^death_spoken_harold` | 30 |
| `^death_spoken_headservant2` | 40 |
| `^death_given_ale` | 50 |
| `^death_given_iou` | 55 |
| `^death_found_combo` | 60 |
| `^death_unlocked_door` | 70 |
| `^death_spoken_saba` | 1 |
| `^death_spoken_tenzing` | 2 |
| `^death_spoken_smithy` | 3 |
| `^death_got_entrancecert` | 4 |
| `^death_given_cert` | 5 |
| `^death_given_supplies` | 6 |
| `^death_got_map` | 7 |
| `^death_scouted_area` | 8 |
| `^death_haroldroll_lower` | 0 |
| `^death_haroldroll_upper` | 3 |
| `^death_playerroll_lower` | 4 |
| `^death_playerroll_upper` | 7 |
| `^death_goldclaimed` | 8 |
| `^harold_money_lower` | 9 |
| `^harold_money_upper` | 23 |
| `^harold_lostall` | 24 |
| `^harold_verydrunk` | 25 |
| `^denulth_given_map` | 26 |
| `^denulth_given_combo` | 27 |
| `^death_map_lower` | 0 |
| `^death_map_upper` | 3 |
| `^death_bet_lower` | 4 |
| `^death_bet_upper` | 13 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `death_ig_solider_wounded` | Soldier | hide | Death Plateau (2840,3589) ×1 |
| `death_ig_solider_sitting1` | Soldier | hide | Burthorpe (2892,3532) ×1 |
| `death_ig_solider_sitting2` | Soldier | hide | Burthorpe (2893,3533) ×1 |
| `death_ig_solider_sitting3` | Soldier | hide | Burthorpe (2894,3532) ×1 |
| `death_ig_sergeant_drilling` | Sergeant | hide | Burthorpe (2893,3541) ×1 |
| `death_ig_solider_drilling` | Soldier | hide | Burthorpe (2891,3537) ×10 |
| `death_ig_sergeant_training` | Sergeant | hide | Burthorpe (2900,3532) ×1 |
| `death_ig_solider_training` | Soldier | hide | Burthorpe (2900,3531) ×2 |
| `death_ig_solider_wander` | Soldier | 48 | Burthorpe (2885,3528) ×5 |
| `death_guard_equiproom` | Harold | hide | Burthorpe (floor 1) (2905,3539) ×1 |
| `death_ig_commander` | Denulth | hide | Burthorpe (2896,3528) ×1 |
| `death_headservant` | Eohric | hide | Burthorpe (floor 1) (2902,3565) ×1 |
| `death_sherpa` | Tenzing | hide | 57 tiles from Death Plateau (2820,3556) ×1 |
| `death_archer1` | Archer | 42 | Burthorpe (floor 1) (2892,3558) ×3; Burthorpe (2897,3549) ×1 |
| `death_archer2` | Archer | 42 | Burthorpe (floor 1) (2893,3559) ×3; Burthorpe (2900,3549) ×1 |
| `death_archer_trapped` | Archer | 42 | Burthorpe (floor 1) (2893,3569) ×1 |
| `death_hermit` | Saba | hide | 1093 tiles from Agility Training Area (2270,4759) ×1 |
| `death_smithy` | Dunstan | hide | Burthorpe (2919,3574) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `death_hermitcave_entrance` | Cave Entrance | Death Plateau (2857,3578) ×1 |
| `death_hermitcave_exit` | Cave Exit | 1087 tiles from Agility Training Area (2268,4750) ×1 |
| `death_harold_door` | Door | Burthorpe (floor 1) (2906,3543) ×1 |
| `death_sherpa_door` | Door | 56 tiles from Death Plateau (2822,3555) ×1 |
| `death_sherpa_backdoor` | Door | 57 tiles from Death Plateau (2820,3557) ×1 |
| `death_castledoor` | Large door | Burthorpe (2894,3566) ×1 |
| `death_stone_mechanism_corner` | Stone Mechanism | Burthorpe (2894,3562) ×4 |
| `death_stone_mechanism_side` | Stone Mechanism | Burthorpe (2894,3563) ×2 |
| `death_fullstyle` | Stile | 56 tiles from Death Plateau (2817,3562) ×1 |
| `death_dangersign_trolls` | Danger sign | Death Plateau (2839,3595) ×1 |
| `death_climbingrocks_top` | Rocks | Death Plateau (2880,3595) ×2 |
| `death_climbingrocks_bottom` | Rocks | Death Plateau (2880,3594) ×2 |

## Items the quest checks for or takes

- Asgarnian ale (`asgarnian_ale`): taken, up to 1 at once
- Blurberry special (`blurberry_special`): taken, up to 1 at once
- Bread (`bread`): taken, up to 10 at once
- Coins (`coins`): taken, up to 12 at once
- Climbing boots (`death_climbingboots`): taken, up to 1 at once
- Combination (`death_combination`): taken, up to 1 at once
- Certificate (`death_entrancecert`): taken, up to 1 at once
- Iou (`death_iou`): taken, up to 1 at once
- Secret way map (`death_secretwaymap`): taken, up to 1 at once
- Spiked boots (`death_spikedboots`): taken, up to 1 at once
- Iron bar (`iron_bar`): taken, up to 1 at once
- Blurberry special (`premade_blurberry_special`): taken, up to 1 at once
- Clue scroll (`trail_clue_medium_anagram015`): checked
- Trout (`trout`): taken, up to 10 at once

## Rewards (quest-complete block)

- 3000 attack xp
- 1 × Steel claws

## Other xp given during the quest

- 0 agility in `[oploc1,death_climbingrocks_bottom]`

