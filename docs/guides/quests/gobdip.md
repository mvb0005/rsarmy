# Goblin Diplomacy

> Generated from `quests/quest_gobdip` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%goblinquest` (complete = `^gobdip_complete` = 6) |
| quest points | 5 |
| journal title | Goblin Diplomacy |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%goblinquest = ^gobdip_not_started [0]`**

- I can start this quest by talking to the Bartender in Port Sarim.

**`%goblinquest = ^gobdip_started [1]`**

- I spoke to the bartender in Port Sarim who heard a rumour that the goblins up by the mountain are arguing about the colour of their armour.
- I should investigate before it turns into a full blown war.

**`%goblinquest = ^gobdip_will_bring_armour [2]`**

- I spoke to Generals Wartface and Bentnoze in the Goblin
- Village and found that the goblins were on the brink of civil war over the colour of their armour. I offered to help the generals by finding another colour that they both like.
- I should bring the goblins some Orange Goblin Armour.

**`%goblinquest = ^gobdip_gave_orange [3]`**

- I gave some Orange Goblin Armour to General Wartface and General Bentnoze, but they didn't like it.
- They asked me to bring them some Blue Goblin Armour to try out instead.

**`%goblinquest = ^gobdip_gave_blue [4]`**

- I gave some Blue Goblin Armour to General Wartface and General Bentnoze, but they didn't like it.
- They asked me to bring them some of their original Brown Goblin Armour to try out instead.

**`%goblinquest = ^gobdip_gave_brown [5]`**

- They asked me to bring them some of their original Brown
- Goblin Armour to try out instead.
- I gave General Wartface and General Bentnoze some of their original Brown Goblin Armour.
- I should see if they liked the Brown Goblin Armour.

**`otherwise`**

- I gave General Wartface and General Bentnoze some of their original Brown Goblin Armour, and it turned out to be their favourite. They're clearly not the smartest, but that's goblins for you.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^gobdip_not_started` | 0 |
| `^gobdip_started` | 1 |
| `^gobdip_will_bring_armour` | 2 |
| `^gobdip_gave_orange` | 3 |
| `^gobdip_gave_blue` | 4 |
| `^gobdip_gave_brown` | 5 |

</details>

## Items the quest checks for or takes

- Goblin mail (`goblin_armour`): taken, up to 1 at once
- Blue goblin mail (`goblin_armour_darkblue`): taken, up to 1 at once
- Orange goblin mail (`goblin_armour_orange`): taken, up to 1 at once

## Rewards (quest-complete block)

- 200 crafting xp
- 1 × Gold bar

