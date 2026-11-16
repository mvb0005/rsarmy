# Sheep Herder

> Generated from `quests/quest_sheepherder` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%sheepherderquest` (complete = `^sheepherder_complete` = 3) |
| quest points | 4 |
| journal title | Sheep Herder |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%sheepherderquest = ^sheepherder_not_started [0]`**

- I can start this quest by speaking to Councillor Halgrive near to the Zoo in East Ardougne.
- Councillor Halgrive asked me to dispose of four plague-bearing sheep just north of Ardougne and I accepted.
- He gave me some poisoned sheep feed to do this.

**`%sheepherderquest > ^sheepherder_tasked_with_talking_to_dr_orbon [1]`**

- I bought some protective clothing from Dr Orbon in the chapel north of Ardougne Zoo. I could now kill the sheep.

**`%sheepherderquest = ^sheepherder_tasked_with_talking_to_dr_orbon [1]`**

- I need to get some protective clothing from Dr Orbon who is in the church just north of Ardougne Zoo

**`%sheepherderquest > ^sheepherder_tasked_with_disposing_of_sheep [2]`**

- I equipped a prod and then I used it to herd the diseased sheep to a pen where I could safely kill them and incinerate their bones.

**`%sheepherderquest = ^sheepherder_tasked_with_disposing_of_sheep [2]`**

- I should return to Councillor Halgrive to collect the reward he has promised me for my hard work.
- I have killed the first sheep and incinerated its bones.
- I have killed the first sheep. Now I must incinerate its bones.
- I have herded the first sheep to the pen. Now I must kill it safely.
- I must find the first sheep and herd it to the pen.
- I have killed the second sheep and incinerated its bones.
- I have killed the second sheep. Now I must incinerate its bones.
- I have herded the second sheep to the pen. Now I must kill it safely.
- I must find the second sheep and herd it to the pen.
- I have killed the third sheep and incinerated its bones.
- I have killed the third sheep. Now I must incinerate its bones.
- I have herded the third sheep to the pen. Now I must kill it safely.
- I must find the third sheep and herd it to the pen.
- I have killed the fourth sheep and incinerated its bones.
- I have killed the fourth sheep. Now I must incinerate its bones.
- I have herded the fourth sheep to the pen. Now I must kill it safely.
- I must find the fourth sheep and herd it to the pen.

**`%sheepherderquest = ^sheepherder_complete [3]`**

- I returned to let Councillor Halgrive know that the plagued sheep were no more and claimed my reward.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^sheepherder_not_started` | 0 |
| `^sheepherder_tasked_with_talking_to_dr_orbon` | 1 |
| `^sheepherder_tasked_with_disposing_of_sheep` | 2 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `plaguesheep_1` | Diseased sheep 1 | hide | 47 tiles from East Ardougne (2609,3344) ×1; 46 tiles from East Ardougne (2610,3343) ×1; 48 tiles from East Ardougne (2610,3345) ×1 |
| `plaguesheep_2` | Diseased sheep 2 | hide | Fishing Guild (2621,3367) ×3 |
| `plaguesheep_3` | Diseased sheep 3 | hide | 45 tiles from Combat Training Camp (2560,3389) ×2; 46 tiles from Combat Training Camp (2561,3390) ×1 |
| `plaguesheep_4` | Diseased sheep 4 | hide | Fishing Guild (2610,3391) ×3 |
| `doctor_orbon` | Doctor Orbon | hide | East Ardougne (2614,3306) ×1 |
| `councillor_halgrive` | Councillor Halgrive | hide | East Ardougne (2617,3299) ×1 |
| `farmer_brumty` | Farmer Brumty | hide | 45 tiles from Fishing Guild (2600,3358) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `plaguesheep_furnace` | Furnace | 43 tiles from Fishing Guild (2605,3360) ×1 |

## Items the quest checks for or takes

- Coins (`coins`): taken, up to 100 at once
- last_useitem (`last_useitem`): taken, up to 1 at once
- Plague jacket (`plague_jacket`): checked
- Plague trousers (`plague_trousers`): checked
- Feed (`poisoned_feed`): checked
- Bones (`sheepbonesa`): checked
- Bones (`sheepbonesb`): checked
- Bones (`sheepbonesc`): checked
- Bones (`sheepbonesd`): checked

## Rewards (quest-complete block)

- 3100 × Coins

