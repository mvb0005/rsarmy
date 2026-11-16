# Priest in Peril

> Generated from `quests/quest_priestperil` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%priestperil` (complete = `^priestperil_complete` = 60) |
| quest points | 1 |
| journal title | Priest in Peril |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%priestperil = ^priestperil_not_started [0]`**

- I can start this quest by speaking to King Roald in Varrock Palace
- I must be able to defeat a level 30 enemy

**`%priestperil = ^priestperil_started [1]`**

- I spoke to King Roald who asked me to investigate why his friend Priest Drezel has stopped communicating with him.
- Drezel lives in a temple to the east of Varrock Palace. I should head there and investigate what's happened to him

**`%priestperil = ^priestperil_agree_to_kill_dog [2]`**

- I headed to the temple where Drezel lives, but it was all locked shut. I spoke through the locked door to Drezel.
- He told me that there was an annoying dog below the temple, and has asked me to kill it for him

**`%priestperil = ^priestperil_killed_dog [3]`**

- He told me that there was an annoying dog below the temple, and asked me to kill it, which I did easily.
- I should tell King Roald everything's fine with Drezel now I have killed that dog for him, and claim my reward

**`%priestperil = ^priestperil_return_to_drezel [4]`**

- When I told Roald what I had done, he was furious. The person who told me to kill the dog wasn't Drezel at all!
- I must return to the temple and find out what happened to the real Drezel, or the King will have me executed!

**`%priestperil = ^priestperil_find_drezel_key [5]`**

- I returned to the temple and found the real Drezel locked in a makeshift cell upstairs, guarded by a vampire.
- I need to find the key to his cell and free him!
- I have found a golden key on one of the monks.
- I have swapped it for an iron key at the monument.

**`%priestperil = ^priestperil_unlocked_drezel [6]`**

- I used a key from the monument to open the cell door but I still have to do something about that vampire
- I should pour some holy water on the coffin.
- I have some water from the River Salve.

**`%priestperil = ^priestperil_poured_blessed_water [7]`**

- I used a key from the monument to open the cell door and used Holy Water to trap the vampire in his coffin.
- I should speak to Drezel again

**`%priestperil = ^priestperil_meet_in_mausoleum [8]`**

- I used a key from the monument to open the cell door and and used Holy Water to trap the vampire in his coffin.
- I should head downstairs to the monument like Drezel asked me to, and assess what damage has been done

**`%priestperil >= ^priestperil_begin_bring_essence [10] & %priestperil < ^priestperil_end_bring_essence [60]`**

- I followed Drezel downstairs only to find that the Salve had been contaminated and now needed purifying.
- I need to bring Drezel fifty rune essences to undo the damage done by the Zamorakians and purify the Salve

**`otherwise`**

- I brought Drezel fifty rune essences and the contaminants were dissolved from the Salve, and Drezel rewarded me for all of my help with an ancient holy weapon to fight with.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^priestperil_not_started` | 0 |
| `^priestperil_started` | 1 |
| `^priestperil_agree_to_kill_dog` | 2 |
| `^priestperil_killed_dog` | 3 |
| `^priestperil_return_to_drezel` | 4 |
| `^priestperil_find_drezel_key` | 5 |
| `^priestperil_unlocked_drezel` | 6 |
| `^priestperil_poured_blessed_water` | 7 |
| `^priestperil_meet_in_mausoleum` | 8 |
| `^priestperil_begin_bring_essence` | 10 |
| `^priestperil_end_bring_essence` | 60 |
| `^priestperil_access_holy_barrier` | 61 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `priestperiltrappedmonk` | Drezel | hide | Temple (floor 2) (3417,3489) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `pip_prisondoor` | Cell door | Temple (floor 2) (3415,3489) ×1 |
| `priestperiltempledoorl` | Large door | Temple (3408,3489) ×1 |
| `priestperiltempledoorr` | Large door | Temple (3408,3488) ×1 |
| `priestperil_coffin_noanim` | Coffin | Temple (floor 2) (3413,3486) ×1 |

## Items the quest checks for or takes

- Bucket of water (`bucket_blessedwater`): taken, up to 1 at once
- Bucket of water (`bucket_murkywater`): taken, up to 1 at once
- Golden key (`pipkey_gold`): checked
- Iron key (`pipkey_iron`): taken, up to 1 at once

## Rewards (quest-complete block)

- 1406 prayer xp
- 1 × Wolfbane

