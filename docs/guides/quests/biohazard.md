# Biohazard

> Generated from `quests/quest_biohazard` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%biohazard` (complete = `^biohazard_complete` = 16) |
| quest points | 3 |
| journal title | Biohazard |

## Requirements found in code

- reads other quests' progress: [regicide](regicide.md) (often a prerequisite; check the journal)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%biohazard = ^biohazard_not_started [0]`**

- I can start this quest by speaking to Elena who is in East
- Ardougne
- I've spoken to Elena, the Mourners stole her distillator

**`%biohazard > ^biohazard_started [1]`**

- I've spoken to Jerico about getting into West Ardougne

**`%biohazard = ^biohazard_started [1]`**

- I need to talk to Jerico about getting over the wall and into West Ardougne

**`%biohazard = ^biohazard_spoken_jerico [2]`**

- Omart will be able to get me over the wall
- He's waiting at the South end of the wall

**`%biohazard = ^biohazard_used_birdfeed [3]`**

- I've chucked some birdfeed onto the Watch Tower

**`%biohazard = ^biohazard_released_pigeons [4]`**

- The Watch Tower is now surrounded by flapping pigeons!
- Maybe I can sneak over the wall while the mourners are distracted

**`%biohazard >= ^biohazard_climbed_ladder [5]`**

- I've crossed the wall into West Ardougne
- Omart and Kilron will stay to help me out again
- Somewhere in this city is Elena's distillator - I must find it and return it to her

**`%biohazard = ^biohazard_poisoned_stew [6]`**

- I have rather unkindly poisoned the mourners' stew by putting rotten apples into it!
- At least the mourners aren't very nice people, so I don't feel bad about this

**`%biohazard > ^biohazard_found_distillator [7]`**

- I've found Elena's Distillator and returned it to her

**`%biohazard = ^biohazard_found_distillator [7]`**

- I managed to find Elena's distillator
- Now I can return the distillator to Elena
- I seem to have mislaid the distillator
- I had better try to find another, or Elena will be upset

**`%biohazard > ^biohazard_given_distillator [10]`**

- Elena gave me some chemicals to take to Guidor

**`%biohazard = ^biohazard_given_distillator [10]`**

- Elena's asked me to take the following items to Guidor who lives in Varrock
- Plague Sample from Elena
- Elena gave me the Plague Sample
- Liquid Honey
- I have the Liquid Honey
- Sulphuric Broline
- I have the Sulphuric Broline
- Ethenea
- I have the Ethenea
- Touch Paper from the Chemist in Rimmington

**`%biohazard > ^biohazard_spoken_chemist [12]`**

- I've given all the items to Guidor

**`%biohazard = ^biohazard_spoken_chemist [12]`**

- The Varrock guards are out looking for someone carrying suspicious materials. I must smuggle the items to Guidor secretly

**`%biohazard = ^biohazard_found_secret [14]`**

- Guidor's findings were very interesting
- Apparently there is no Plague!
- I should see what Elena thinks of this

**`%biohazard = ^biohazard_reported_elena [15]`**

- I've told Elena Guidor's findings, she was horrified!
- I need to confront the King of East Ardougne

**`%biohazard = ^biohazard_complete [16]`**

- I've spoken to King Lathas, he admits the Plague was fake!
- I have been given permission to use the Royal Training
- Gounds which are located North West of Ardougne
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^biohazard_not_started` | 0 |
| `^biohazard_started` | 1 |
| `^biohazard_spoken_jerico` | 2 |
| `^biohazard_used_birdfeed` | 3 |
| `^biohazard_released_pigeons` | 4 |
| `^biohazard_climbed_ladder` | 5 |
| `^biohazard_poisoned_stew` | 6 |
| `^biohazard_found_distillator` | 7 |
| `^biohazard_given_distillator` | 10 |
| `^biohazard_spoken_chemist` | 12 |
| `^biohazard_found_secret` | 14 |
| `^biohazard_reported_elena` | 15 |
| `^hops_correct` | 1 |
| `^chancy_correct` | 2 |
| `^devinci_correct` | 3 |
| `^hops_given` | 4 |
| `^chancy_given` | 5 |
| `^devinci_given` | 6 |
| `^hops_wrong` | 7 |
| `^chancy_wrong` | 8 |
| `^devinci_wrong` | 9 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `gambler1` | Chancy | hide | Rimmington (2935,3219) ×1 |
| `gambler2` | Chancy | hide | 78 tiles from Champions' Guild (3270,3391) ×1 |
| `artist1` | DeVinci | hide | Rimmington (2933,3219) ×1 |
| `artist2` | DeVinci | hide | 81 tiles from Champions' Guild (3274,3390) ×1 |
| `jerico` | Jerico | hide | East Ardougne (2612,3324) ×1 |
| `guidors_wife` | Guidor's wife | hide | 85 tiles from Champions' Guild (3281,3383) ×1 |
| `guidor` | Guidor | hide | 84 tiles from Exam Centre (3285,3381) ×1 |
| `drunk1` | Hops | hide | Melzar's Maze (2931,3219) ×1 |
| `drunk2` | Hops | hide | 75 tiles from Champions' Guild (3268,3389) ×1 |
| `chemist` | Chemist | hide | Rimmington (2934,3210) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `guidordoor` | Door | 85 tiles from Champions' Guild (3282,3382) ×1 |
| `biowatchtower` | Watchtower | East Ardougne (2561,3301) ×7; West Ardougne (2559,3301) ×2 |
| `jericoscupboardopen` | Cupboard | script-spawned or not placed |
| `mournercauldron` | Cauldron | West Ardougne (2543,3332) ×1 |
| `bionursescupboardopen` | Cupboard | script-spawned or not placed |
| `mournerquaters_gatel` | Gate | West Ardougne (floor 1) (2551,3326) ×1 |
| `mournerquaters_gater` | Gate | West Ardougne (floor 1) (2551,3325) ×1 |
| `mournercrateup` | Crate | West Ardougne (floor 1) (2554,3327) ×1 |

## Items the quest checks for or takes

- Bird feed (`birdfeed`): taken, up to 1 at once
- Distillator (`distillator`): checked
- Ethanea (`ethenea`): taken, up to 1 at once
- Liquid honey (`liquid_honey`): taken, up to 1 at once
- Key (`mournerkeytw`): checked
- Pigeon cage (`pigeons`): taken, up to 1 at once
- Plague sample (`plaguesample`): taken, up to 1 at once
- Big book of bangs (`regicide_alchemy`): checked
- Rotten apples (`rottenapples`): taken, up to 1 at once
- Sulphuric broline (`sulphuric_broline`): taken, up to 1 at once
- Touch paper (`touch_paper`): taken, up to 1 at once

## Rewards (quest-complete block)

- 1250 thieving xp

