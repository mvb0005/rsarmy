# Ernest the Chicken

> Generated from `quests/quest_haunted` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%haunted` (complete = `^haunted_complete` = 3) |
| quest points | 4 |
| journal title | Ernest the Chicken |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%haunted = ^haunted_not_started [0]`**

- I can start this quest by speaking to Veronica who is outside Draynor Manor
- There aren't any requirements for this quest

**`%haunted = ^haunted_started [1]`**

- I have spoken to Veronica
- I need to find Ernest
- He went into Draynor Manor and hasn't returned

**`%haunted = ^haunted_spoken_to_oddenstein [2]`**

- I've spoken to Dr Oddenstein, and discovered Ernest is a chicken
- I need to bring Dr Oddenstein parts for his machine
- 1 Oil Can
- 1 Pressure Gauge
- 1 Rubber Tube

**`otherwise`**

- I have collected all the parts for the machine
- Dr Oddenstein thanked me for helping fix his machine
- We turned Ernest back to normal and he rewarded me
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^haunted_not_started` | 0 |
| `^haunted_started` | 1 |
| `^haunted_spoken_to_oddenstein` | 2 |

</details>

## Objects you interact with

| loc | name | where |
|---|---|---|
| `haunteddoorl` | Large door | Draynor Manor (3108,3353) ×1 |
| `haunteddoorr` | Large door | Draynor Manor (3109,3353) ×1 |
| `hauntedcompostheap` | Compost heap | Draynor Manor (3084,3360) ×1 |
| `closet_door` | Door | 55 tiles from Necromancer (2672,3298) ×2; 61 tiles from Necromancer (2672,3304) ×2; +5 more places |
| `hauntedfountain` | Fountain | Draynor Manor (3087,3334) ×1 |
| `hauntedleverup` | Lever | Draynor Manor (3096,3357) ×1 |
| `puzzle_ladder_top` | Ladder | Draynor Manor (3092,3362) ×1 |
| `puzzle_ladder` | Ladder | Draynor Manor (underground) (3117,9754) ×1 |

## Items the quest checks for or takes

- Key (`closet_key`): checked
- Fish food (`fish_food`): taken, up to 1 at once
- Oil can (`oil_can`): checked
- Poison (`poison`): taken, up to 1 at once
- Poisoned fish food (`poisoned_fish_food`): taken, up to 1 at once
- Pressure gauge (`pressure_gauge`): checked
- Rubber tube (`rubber_tube`): checked

## Rewards (quest-complete block)

- 300 × Coins

