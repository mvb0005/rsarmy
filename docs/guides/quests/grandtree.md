# The Grand Tree

> Generated from `quests/quest_grandtree` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%grandtree` (complete = `^grandtree_complete` = 160) |
| quest points | 5 |
| journal title | The Grand Tree |

## Requirements found in code

- `stat(agility) < 25` in `[if_button,questlist:grandtree]` (quests/quest_grandtree/scripts/grandtree_journal.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%grandtree = ^grandtree_not_started [0]`**

- I can start this quest at the Grand Tree in the Gnome
- Stronghold by speaking to King Narnode Shareen.
- I must have:
- Level 25 Agility.
- High enough combat to defeat a level 172 demon.

**`%grandtree = ^grandtree_started [10]`**

- King Narnode has told me that the Grand Tree is dying and has asked me to help. He has asked me to take a sample of bark to the gnome Hazelmere who lives on an island east of Yanille. I will need to translate what he says using the translation book Narnode gave me.
- King Narnode has told me that the Grand Tree is dying and has asked me to help. I have taken a bark sample from the
- Grand tree from King Narnode to Hazelmere.

**`%grandtree = ^grandtree_spoken_hazelmere [20]`**

- Hazelmere took the bark sample and gave me a message that I need to translate using the translation book. I then need to give the message to King Narnode.
- Hazelmere took the bark sample and gave me a message that I translated and passed on to Kind Narnode. It seems that Daconia rocks are killing the Grand tree!

**`%grandtree = ^grandtree_relayed_message_narnode [30]`**

- The King wants me to tell Glough about the Daconia rocks.
- He lives in a tree house just in front of the Grand Tree.
- On instructions from the King, I found Glough to tell him about the Daconia rocks.

**`%grandtree = ^grandtree_spoken_glough [40]`**

- I told Glough about the Daconia rocks and he blames it on humans. Maybe I should have a chat with King Narnode.
- I told Glough about the Daconia rocks and he blames it on humans.

**`%grandtree = ^grandtree_found_prisoner [50]`**

- King Narnode said I can speak to Charlie, the prisoner at the top of the Grand Tree.
- I found Charlie, the prisoner, and talked to him.

**`%grandtree = ^grandtree_spoken_prisoner [60]`**

- I spoke to Charlie and agreed to search Glough's house, which is just in front of the Grand Tree.

**`%grandtree = ^grandtree_found_journal [70]`**

- I found Glough's journal in his tree house.
- I should go speak to him again.
- Glough threw me in prison but the King freed me!

**`%grandtree = ^grandtree_released_prison [80]`**

- King Narnode has told me to use the glider. Charlie told me to go to the shipyard in the Karamja jungle and speak to the foreman. The password is Ka-Lu-Min
- I crash landed in Karamja jungle and made my way to the shipyard.

**`%grandtree = ^grandtree_obtained_lumber_order [90]`**

- I have an invoice that the foreman had. I need to find more proof of Glough's plans.

**`%grandtree = ^grandtree_clue_charlie [100]`**

- Charlie has suggested I ask Anita for the keys to Glough's chest. She lives west of the toad swamp.
- I asked Anita, Glough's girlfriend, for the keys to Glough's chest.
- I found invasion plans in Glough's chest!

**`%grandtree = ^grandtree_found_invasion_plans [110]`**

- I should talk to the King and see what he says...

**`%grandtree = ^grandtree_given_twigs [120]`**

- King Narnode isn't convinced but gave me some twigs found at Glough's house. I wonder what they are for?
- I used the twigs to open a trap door in Glough's house.

**`%grandtree = ^grandtree_unlocked_trapdoor [130]`**

- I should investigate what's behind the trap door in Glough's house.
- I defeated the Black Demon that Glough set on me! Glough fled like the coward he really is.

**`%grandtree = ^grandtree_defeated_black_demon [140]`**

- I should talk to King Narnode and tell him what happened.
- He should be in these caves somewhere.
- I should talk the King and tell him what happened.

**`%grandtree = ^grandtree_searching_daconia [150]`**

- King Narnode has seen the light. I have found a Daconia rock that was hidden amongst the Grand Tree's roots.
- I need to give it to the King.
- King Narnode has seen the light. I need to find a Daconia rock that is hidden amongst the Grand Tree's roots.
- King Narnode has seen the light. I found the last of the
- Daconia rocks and the Grand Tree is safe.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^grandtree_not_started` | 0 |
| `^grandtree_started` | 10 |
| `^grandtree_spoken_hazelmere` | 20 |
| `^grandtree_relayed_message_narnode` | 30 |
| `^grandtree_spoken_glough` | 40 |
| `^grandtree_found_prisoner` | 50 |
| `^grandtree_spoken_prisoner` | 60 |
| `^grandtree_found_journal` | 70 |
| `^grandtree_released_prison` | 80 |
| `^grandtree_obtained_lumber_order` | 90 |
| `^grandtree_clue_charlie` | 100 |
| `^grandtree_found_invasion_plans` | 110 |
| `^grandtree_given_twigs` | 120 |
| `^grandtree_unlocked_trapdoor` | 130 |
| `^grandtree_defeated_black_demon` | 140 |
| `^grandtree_searching_daconia` | 150 |
| `^narnode_trapdoor_coord` | 0_38_54_32_42 |
| `^grandtree_jail_coord` | 3_38_54_32_40 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `grandtree_blackdemon` | Black Demon | 172 | not placed in maps (script-spawned) |
| `grandtree_narnode` | King Narnode Shareen | hide | Grand Tree (underground) (2464,9897) ×1; Grand Tree (2466,3497) ×1 |
| `grandtree_charlie` | Charlie | hide | not placed in maps (script-spawned) |
| `grandtree_femi` | Femi | hide | 49 tiles from Agility Training Area (2459,3382) ×1 |
| `grandtree_anita` | Anita | hide | Swamp (floor 1) (2390,3514) ×1 |
| `grandtree_glough` | Glough | hide | Baxtorian Falls (floor 1) (2478,3463) ×1 |
| `grandtree_foreman` | Foreman | 23 | Ship Yard (2999,3043) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `grandtree_trapdoorunder` | Trap door | Grand Tree (2463,3497) ×1 |
| `grandtree_climbtree` | Tree | Baxtorian Falls (floor 1) (2484,3464) ×1 |
| `grandtree_downtree` | Tree | Baxtorian Falls (floor 2) (2485,3464) ×1 |
| `grandtree_trapdoorclosed` | Trapdoor | Baxtorian Falls (floor 2) (2487,3464) ×1 |
| `grandtree_chestclosed` | Closed chest | Baxtorian Falls (floor 1) (2482,3462) ×1 |
| `grandtree_cupboardclosed` | Cupboard | Baxtorian Falls (floor 1) (2476,3465) ×1 |
| `grandtree_cupboardopen` | Cupboard | script-spawned or not placed |
| `grandtree_rootdoor` | Roots | Grand Tree (underground) (2466,9904) ×1 |

## Items the quest checks for or takes

- Coins (`coins`): taken, up to 1000 at once
- Bark sample (`grandtree_barksample`): checked
- Daconia rock (`grandtree_daconiarock`): checked
- Invasion plans (`grandtree_invasionplans`): taken, up to 1 at once
- Translation book (`grandtree_translationbook`): checked
- Clue scroll (`trail_clue_medium_anagram013`): checked

## Rewards (quest-complete block)

- 7900 agility xp
- 18400 attack xp
- 2150 magic xp

## Other xp given during the quest

- 0 agility in `[oploc1,grandtree_climbtree]`
- 0 agility in `[oploc1,grandtree_downtree]`

