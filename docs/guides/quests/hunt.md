# Pirate's Treasure

> Generated from `quests/quest_hunt` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%hunt` (complete = `^hunt_complete` = 4) |
| quest points | 2 |
| journal title | Pirate's Treasure |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%hunt = ^hunt_not_started [0]`**

- I can start this quest by speaking to Redbeard Frank who is at Port Sarim.
- There aren't any requirements for this quest.

**`%hunt = ^hunt_fetch_rum [1]`**

- I have spoken to Redbeard Frank. He has agreed to tell me the location of some treasure for some Karamja Rum.
- I have the rum, and now I need to find a way to get the rum off Karamja. This might be tricky, as the Customs Officers are searching people for it.
- I need to go to Karamja and buy some rum. I hope it is not too expensive.
- I have taken employment on the banana plantation, as the
- Customs Officers might not notice the rum if it is covered in bananas.
- I have hidden my rum in the crate. I should fill it with bananas and speak to Luthas to have it shipped over.
- I have spoken to Luthas, and the crate has been shipped to Wydin's store in Port Sarim. Now all I have to do is get to it.
- I have taken employment on the banana plantation, as the Customs Officers might not notice the rum if it is covered in bananas.
- I'm sure I will be able to hide my rum in the next crate destined for Wydin's store.
- I have hidden my rum in the crate. I should fill it with bananas and speak to Luthas and have it shipped over.
- I have hidden my rum in the crate and filled it with bananas. I should speak to Luthas and have it shipped over.
- Now all I need is some rum to hide in the next crate destined for Wydin's store.
- I have spoken to Luthas, and the crate has been shipped to to Wydin's store in Port Sarim. Now all I have to do is get to it.
- I have taken a job at Wydin's store. I now have access to the back room of his shop where the rum is hidden.
- I have the Karamja Rum. I should take it to Redbeard Frank.
- I had some rum, but I seem to have lost it. I will need to smuggle some more off Karamja.

**`%hunt = ^hunt_received_key [2]`**

- I have smuggled some rum off Karamja, and retrieved it from the back room of Wydin's shop.
- I have given the rum to Redbeard Frank. He has told me that the treasure is hidden in the chest in the upstairs room of the Blue Moon Inn in Varrock.
- I have opened the chest in the Blue Moon, and found a note inside. I think it will tell me where to dig.
- I have a key that can be used to unlock the chest that hold the treasure.
- I have lost the key that Redbeard Frank gave me. I should see if he has another.

**`%hunt = ^hunt_read_note [3]`**

- The note reads 'Visit the city of the White Knights. In the park, Saradomin points to the X which marks the spot.'

**`otherwise`**

- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^hunt_not_started` | 0 |
| `^hunt_fetch_rum` | 1 |
| `^hunt_received_key` | 2 |
| `^hunt_read_note` | 3 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `luthas` | Luthas | hide | 71 tiles from Rimmington (2939,3154) ×1 |
| `redbeard_frank` | Redbeard Frank | hide | Port Sarim (3053,3250) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `bananacrate` | Crate | 73 tiles from Rimmington (2943,3151) ×1 |
| `wydindoor` | Door | Port Sarim (3012,3204) ×1 |
| `grocerycrate` | Crate | 40 tiles from Port Sarim (3009,3207) ×1 |
| `piratechest` | Chest | 45 tiles from Champions' Guild (floor 1) (3218,3396) ×1 |

## Items the quest checks for or takes

- Banana (`banana`): taken, up to 1 at once
- Chest key (`chest_key`): taken, up to 1 at once
- Karamjan rum (`karamja_rum`): taken, up to 1 at once
- Pirate message (`piratemessage`): checked
- Clue scroll (`trail_clue_medium_anagram012`): checked

## Rewards (quest-complete block)

- 450 × Coins
- 1 × Gold ring
- 1 × Emerald

