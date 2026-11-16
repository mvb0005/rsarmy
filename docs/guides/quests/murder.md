# Murder Mystery

> Generated from `quests/quest_murder` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%murderquest` (complete = `^murder_complete` = 2) |
| quest points | 3 |
| journal title | Murder Mystery |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%murderquest = ^murder_not_started [0]`**

- I can start this quest by speaking to one of the Guards at the Sinclair Mansion, North of the Seer's Village

**`%murderquest = ^murder_started [1]`**

- Lord Sinclair, a prominent nobleman, had been horribly murdered at his mansion. The guards had been sent to investigate his murder, but have been completely stuck.
- One of the guards has asked me for my help in solving the murder. I should examine the crime scene very closely for evidence, and investigate everybody in the area carefully
- I have found some coloured thread. It might be useful.
- I have taken the murder weapon. I think it might help me.
- I have a strange smelling pot. It seems like a clue.
- One of the guards asked me for my help in solving the murder. After careful examination of the crime scene and interrogating all suspects, I worked out who was guilty.
- I have indisputable evidence of who the murderer must be.
- I should take it to one of the Guards immediately.

**`%murderquest = ^murder_complete [2]`**

- One of the guards asked me for my help in solving the murder. After careful examination of the crime scene and interrogating all suspects, I worked out who was guilty. I took the evidence I had collected to the Guards and explained how it could identify the killer. Impressed with my deductions, the killer was arrested and I was given a fair reward for my help in solving the crime.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^murder_not_started` | 0 |
| `^murder_started` | 1 |
| `^poisonproof_spoken_salesman` | 1 |
| `^poisonproof_spoken_murderer` | 2 |
| `^poisonproof_searched_loc` | 3 |
| `^murder_found_thread` | 1 |
| `^murder_found_fingerprints` | 2 |
| `^murderer_anna` | 1 |
| `^murderer_bob` | 2 |
| `^murderer_carol` | 3 |
| `^murderer_david` | 4 |
| `^murderer_elizabeth` | 5 |
| `^murderer_frank` | 6 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `murderguard` | Guard | hide | Sinclair Mansion (2739,3577) ×2 |
| `mary_the_maid` | Mary | hide | Sinclair Mansion (floor 1) (2736,3576) ×1 |
| `hobbes_the_butler` | Hobbes | hide | Sinclair Mansion (2736,3575) ×1 |
| `bob_sinclair` | Bob | hide | Sinclair Mansion (2748,3559) ×1 |
| `gossipy_man` | Gossip | hide | Sinclair Mansion (2735,3560) ×2 |
| `anna_sinclair` | Anna | hide | Sinclair Mansion (2734,3575) ×1 |
| `donovan_the_family_handyman` | Donovan the Family Handyman | hide | Sinclair Mansion (floor 1) (2745,3576) ×1 |
| `pierre_the_family_dog_handler` | Pierre | hide | Sinclair Mansion (2750,3576) ×1 |
| `stanford_the_gardener` | Stanford | hide | Sinclair Mansion (2731,3579) ×1 |
| `david_sinclair` | David | hide | Sinclair Mansion (2739,3581) ×1 |
| `louisa_the_cook` | Louisa | hide | Sinclair Mansion (2734,3581) ×1 |
| `elizabeth_sinclair` | Elizabeth | hide | Sinclair Mansion (floor 1) (2746,3581) ×1 |
| `frank_sinclair` | Frank | hide | Sinclair Mansion (2742,3577) ×1 |
| `carol_sinclair` | Carol | hide | Sinclair Mansion (floor 1) (2734,3581) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `loc_2650` | Sinclair family compost heap | Sinclair Mansion (2730,3572) ×1 |
| `quest_murder_beehive` | Sinclair family beehive | Sinclair Mansion (2730,3559) ×1 |
| `murderdrain` | Sinclair mansion drain | Sinclair Mansion (2736,3573) ×1 |
| `loc_2653` | Spiders' nest | Sinclair Mansion (floor 1) (2740,3574) ×1 |
| `murderfountain` | Sinclair family fountain | Sinclair Mansion (2747,3563) ×1 |
| `murdersign` | Sinclair family crest | Sinclair Mansion (2746,3573) ×1 |
| `murderbarrela` | Annas' barrel | Sinclair Mansion (2733,3575) ×1 |
| `murderbarrelb` | Bobs' barrel | Sinclair Mansion (2733,3578) ×1 |
| `murderbarrelc` | Carols' barrel | Sinclair Mansion (floor 1) (2733,3581) ×1 |
| `murderbarreld` | Davids' barrel | Sinclair Mansion (floor 1) (2733,3578) ×1 |
| `murderbarrele` | Elizabeths' barrel | Sinclair Mansion (floor 1) (2747,3581) ×1 |
| `murderbarrelf` | Franks' barrel | Sinclair Mansion (floor 1) (2747,3577) ×1 |
| `flourbarrel` | Barrel of flour | Sinclair Mansion (2735,3582) ×1 |
| `murdersacks` | Sacks | Sinclair Mansion (2731,3582) ×2 |
| `murderdoggatel` | Sturdy wooden gate | Sinclair Mansion (2750,3578) ×1 |
| `murderdoggater` | Sturdy wooden gate | Sinclair Mansion (2749,3578) ×1 |
| `loc_2666` | Smashed window | Sinclair Mansion (2747,3577) ×2 |

## Items the quest checks for or takes

- Unknown print (`murderfingerprint1`): taken, up to 1 at once
- Flypaper (`murderpaper`): taken, up to 1 at once
- Pungent pot (`murderpot2`): checked
- Criminals' thread (`murderthreadb`): checked
- Criminals' thread (`murderthreadg`): checked
- Criminals' thread (`murderthreadr`): checked
- Criminals' dagger (`murderweapon`): checked
- Pot (`pot_empty`): taken, up to 1 at once
- Pot of flour (`pot_flour`): taken, up to 1 at once
- Clue scroll (`trail_clue_easy_vague028`): checked
- Clue scroll (`trail_clue_medium_anagram009`): checked

## Rewards (quest-complete block)

- 1406 crafting xp
- 2000 × Coins

