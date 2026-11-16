# Monk's Friend

> Generated from `quests/quest_drunkmonk` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%drunkmonkquest` (complete = `^drunkmonk_complete` = 80) |
| quest points | 1 |
| journal title | Monk's Friend |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%drunkmonkquest = ^drunkmonk_not_started [0]`**

- I can start this quest by speaking to Brother Omad in the
- Monastery south of Ardougne

**`%drunkmonkquest = ^drunkmonk_spoken_to_omad [10]`**

- Brother Omad asked me to recover a child's blanket.
- I need to find a secret cave that is hidden under a ring of stones in the forest south of Ardougne

**`%drunkmonkquest = ^drunkmonk_retrieved_blanket [20]`**

- I found the secret cave and gave back the blanket.

**`%drunkmonkquest = ^drunkmonk_looking_cedric [30]`**

- I agreed to find Brother Cedric. He is somewhere in the forest south of Ardougne

**`%drunkmonkquest = ^drunkmonk_finding_water [40]`**

- I found Brother Cedric in the forest south of Ardougne.
- I need to take him a jug of water

**`%drunkmonkquest = ^drunkmonk_given_water [50], ^drunkmonk_fixing_cart [60]`**

- I found Brother Cedric in the forest south of Ardougne. I sobered him up.
- He needs some wood for his cart

**`%drunkmonkquest = ^drunkmonk_fixed_cart [70]`**

- I found Brother Cedric in the forest south of Ardougne. I sobered him up and I helped him fix his cart.
- Brother Cedric said that I should tell Brother Omad that he is on the way.

**`%drunkmonkquest = ^drunkmonk_complete [80]`**

- I had a party with the Monks. There were party balloons and we danced the night away!
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^blanket_ladder_coord` | 0_40_50_1_22 |
| `^drunkmonk_not_started` | 0 |
| `^drunkmonk_spoken_to_omad` | 10 |
| `^drunkmonk_retrieved_blanket` | 20 |
| `^drunkmonk_looking_cedric` | 30 |
| `^drunkmonk_finding_water` | 40 |
| `^drunkmonk_given_water` | 50 |
| `^drunkmonk_fixing_cart` | 60 |
| `^drunkmonk_fixed_cart` | 70 |

</details>

## Rewards (quest-complete block)

- 2000 woodcutting xp
- 8 × Law rune

