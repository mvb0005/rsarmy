# Hazeel Cult

> Generated from `quests/quest_hazeelcult` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%hazeelcultquest` (complete = `^hazeelcult_complete` = 9) |
| quest points | 1 |
| journal title | Hazeel Cult |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%hazeelcultquest = ^hazeelcult_not_started [0]`**

- I can start this quest by talking to Sir Ceril Carnillean at the house due West of Ardougne Zoo
- I spoke to Sir Ceril Carnillean at his house, and agreed to help him investigate the theft of a family heirloom.

**`%hazeelcultquest = ^hazeelcult_started [2]`**

- The Cult who were responsible live in a cave South of the
- Carnillean Mansion near the start of the forest
- I found a member of the cult called Clivet at the entrance to the cult's hideout, south of Ardougne.

**`%hazeelcultquest = ^hazeelcult_spoken_clivet [3]`**

- He told me a pack of lies about the Carnilleans, then asked me to join the cult. Obviously, I refused.
- I was still no closer to recovering the missing armour

**`%hazeelcultquest = ^hazeelcult_clivet_decision [4] & %hazeelcult_side = ^hazeelcult_evilside [1]`**

- Clivet told me the truth about the Carnilleans, and I decided I would help them in their revenge. He gave me some poison to put into the family's food
- Having decided to assist the cult in their mission to revive Hazeel, I have poisoned some food to try and poison the Carnilleans.

**`%hazeelcultquest = ^hazeelcult_poured_poison [5] & %hazeelcult_side = ^hazeelcult_evilside [1]`**

- I spoke to Clivet and he told me that I had failed, but he gave me an amulet anyway.
- By turning the sewer valves in the directions shown by the amulet, I can take the sewer raft to the hideout
- I should report back to Clivet.
- Then I managed to take the sewer rafts to the cult hideout.

**`%hazeelcultquest =  ^hazeelcult_finished_side_task [6] & %hazeelcult_side = ^hazeelcult_evilside [1]`**

- Alomone told me to find a spell scroll that is hidden somewhere within the Carnillean household
- I found the scroll needed to revive Hazeel in a secret compartment upstairs at the Carnillean Mansion.

**`%hazeelcultquest = ^hazeelcult_given_armour_or_scroll [7] & %hazeelcult_side = ^hazeelcult_evilside [1]`**

- I should take the scroll to Alomone so they can perform the ceremony to revive Hazeel and get my reward.
- I gave Alomone the scroll from the Carnillean Mansion and helped perform the revivification of Hazeel.
- I was rewarded for all of my help in returning Hazeel to his followers.
- QUEST COMPLETE!

**`%hazeelcultquest = ^hazeelcult_clivet_decision [4] & %hazeelcult_side ! ^hazeelcult_evilside [1]`**

- After speaking to him, he jumped onto a raft and headed into the sewer system. I need to find a way to follow.
- I managed to enter the hideout, kill the cult leader and retrieve the armour. I discovered that Jones the Butler was secretly a member of the cult and a traitor.

**`%hazeelcultquest =  ^hazeelcult_finished_side_task [6] & %hazeelcult_side ! ^hazeelcult_evilside [1]`**

- I should return Ceril's armour and tell him about Jones
- I returned the armour, but Ceril didn't believe Jones was involved with the cult and was responsible for the theft.

**`%hazeelcultquest = ^hazeelcult_given_armour_or_scroll [7] & %hazeelcult_side ! ^hazeelcult_evilside [1]`**

- I have to find some evidence linking Butler Jones to the Cult so that I can clear my name and claim my reward
- I found undeniable evidence that the Butler was involved with the cult and gave it to Ceril. My name was cleared and I graciously accepted the reward for all of my help.

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^hazeelcult_not_started` | 0 |
| `^hazeelcult_started` | 2 |
| `^hazeelcult_spoken_clivet` | 3 |
| `^hazeelcult_clivet_decision` | 4 |
| `^hazeelcult_poured_poison` | 5 |
| `^hazeelcult_finished_side_task` | 6 |
| `^hazeelcult_given_armour_or_scroll` | 7 |
| `^hazeelcult_goodside` | 0 |
| `^hazeelcult_evilside` | 1 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `alomone_hazeel_cultist` | Alomone | 13 | Zoo (underground) (2609,9670) ×1 |
| `philipe_carnillean` | Philipe Carnillean | hide | 40 tiles from East Ardougne (2565,3273) ×1 |
| `butler_jones_hazeel_cultist` | Butler Jones | hide | East Ardougne (2569,3272) ×1; East Ardougne (floor 1) (2573,3269) ×1 |
| `claus_carnillean` | Claus the chef | hide | 41 tiles from East Ardougne (underground) (2566,9670) ×1 |
| `hazeel_cultist` | Hazeel Cultist | 13 | Zoo (underground) (2602,9680) ×5 |
| `clivet_hazeel_cultist` | Clivet | 13 | East Ardougne (underground) (2566,9683) ×1 |
| `sir_ceril_carnillean` | Ceril Carnillean | hide | 41 tiles from East Ardougne (2565,3271) ×1; East Ardougne (floor 1) (2573,3268) ×1 |
| `guard_carnillean` | Guard | hide | East Ardougne (2570,3275) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `hazeelcultcave` | Cave entrance | 49 tiles from Zoo (2585,3233) ×1 |
| `hazeelcultstairs` | Stairs | East Ardougne (underground) (2570,9683) ×1 |
| `hazeelsewerraft` | Raft | East Ardougne (underground) (2567,9679) ×6 |
| `loc_2854` | Wall | East Ardougne (floor 1) (2572,3270) ×1 |
| `hazeelcbshut` | Cupboard | East Ardougne (floor 1) (2573,3267) ×1 |
| `hazeelcbopen` | Cupboard | script-spawned or not placed |
| `carnilleanshutchest` | Chest | East Ardougne (floor 2) (2571,3269) ×1 |
| `carnilleanopenchest` | Chest | script-spawned or not placed |
| `carnilleancrate` | Crate | East Ardougne (underground) (2571,9669) ×1 |
| `carnilleanrange` | Range | 42 tiles from East Ardougne (underground) (2564,9672) ×1 |

## Items the quest checks for or takes

- Carnillean armour (`carnillean_armour`): taken, up to 1 at once
- Key (`carnilleanchestkey`): checked
- Scroll of hazeel (`hazeel_scroll`): taken, up to 1 at once
- Mark of hazeel (`mark_of_hazeel`): checked
- Poison (`poison`): taken, up to 1 at once

## Rewards (quest-complete block)

- 5 × Coins
- 1500 thieving xp
- 2000 × Coins

