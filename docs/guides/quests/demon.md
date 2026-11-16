# Demon Slayer

> Generated from `quests/quest_demon` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%demonstart` (complete = `^demon_complete` = 30) |
| quest points | 3 |
| journal title | Demon Slayer |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%demonstart = ^demon_not_started [0]`**

- I can start this quest by speaking to the Gypsy in the tent in Varrock's main square
- I must be able to defeat an apocalyptic demon!

**`%demonstart = ^demon_talked_aris [1]`**

- I spoke to the Gypsy in Varrock Square who saw my future.
- Unfortunately it involved killing a demon who nearly destroyed Varrock over 150 years ago.
- To defeat the demon I need the magical sword of Silverlight.
- I should ask Sir Prysin in Varrock Palace where it is.

**`%demonstart = ^demon_key_hunt [2] \| (%demonstart >= ^demon_find_bones [3] & %demonstart <= ^demon_got_traiborn_key [28])`**

- Now I have all 3 keys I should go and speak to Sir
- Prysin and collect the magical sword Silverlight from him.
- Sir Prysin needs 3 keys before he can give me Silverlight.
- I have the 1st Key with me.
- The 1st Key was dropped down the palace kitchen drains.
- Maybe some water can dislodge it.
- I have the 2nd Key with me.
- The 2nd Key is with Captain Rovin in Varrock Palace.
- I have the 3rd Key with me.
- The 3rd Key is with Wizard Traiborn at the Wizards' Tower, south of Draynor Village.
- Traiborn needs <tostring($bones_needed)> more bones.

**`%demonstart = ^demon_silverlight [29]`**

- I reclaimed the magical sword Silverlight from Sir Prysin.
- Now I should go to the stone circle south of the city and destroy Delrith using Silverlight!

**`otherwise`**

- Using its power I managed to destroy the demon Delrith like the great hero Wally did many years before.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^demon_not_started` | 0 |
| `^demon_talked_aris` | 1 |
| `^demon_key_hunt` | 2 |
| `^demon_find_bones` | 3 |
| `^demon_got_traiborn_key` | 28 |
| `^demon_silverlight` | 29 |

</details>

## Objects you interact with

| loc | name | where |
|---|---|---|
| `questdrain` | Drain | Palace (3225,3495) ×1 |

## Items the quest checks for or takes

- Bucket of water (`bucket_water`): taken, up to 1 at once
- Key (`silverlight_key_1`): checked
- Key (`silverlight_key_2`): checked
- Key (`silverlight_key_3`): checked

## Rewards (quest-complete block)

- see journal; rewards are given outside the complete block

