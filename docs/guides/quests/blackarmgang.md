# Shield of Arrav

> Generated from `quests/quest_blackarmgang` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%phoenixgang` (complete = `^phoenixgang_complete` = 10) |
| quest points | 1 |
| journal title | Shield of Arrav |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%blackarmgang = ^blackarmgang_not_started [0] & %phoenixgang = ^phoenixgang_not_started [0]`**

- I can start this quest by speaking to Reldo in Varrock's
- Palace Library, or by speaking to the Tramp near the Blue Moon Inn in Varrock.
- I will need the help of a Fellow Adventurer and some combat experience may be an advantage.

**`%blackarmgang < ^blackarmgang_joined [3]`**

- Reldo says there is a quest hidden in one of the books in his library somewhere. I should look for it and see.
- I read about a valuable shield stolen long ago by a gang of thieves with an outstanding reward upon it.
- I should ask Reldo in the Varrock palace library if he knows anything more about this.
- Reldo told me that the fur trader in Varrock, named
- Baraek, knows about the Phoenix Gang. I should speak to him next.
- Baraek told me that the 'Phoenix Gang' have a hideout in the south-eastern part of Varrock, disguising themselves as the VTAM Corporation. I should find them and join.
- Baraek told me that the 'Phoenix Gang' have a hideout in the south-eastern part of Varrock, disguising themselves as the VTAM Corporation.
- I spoke to Straven in the Phoenix Gang Headquarters south east of the Blue Moon Inn. He offered to let me join the Gang in return for killing Jonny the Beard and recovering an Intelligence Report from him.
- I confronted and killed Jonny the Beard in the Blue
- Moon Inn and took an Intelligence Report from him. I should take this Report to Straven.
- I spoke to Straven in the Phoenix Gang Headquarters south east of the Blue Moon Inn. He offered to let me join the Gang in return for killing Jonny the Beard and recovering an Intelligence Report from him. I can find
- Jonny in the Blue Moon Inn.
- Moon Inn and took an Intelligence Report from him. I gave this Report to Straven and he allowed me to join the
- Phoenix Gang.
- I searched the Phoenix Gang Headquarters and found what seemed to be half of the Shield of Arrav. A
- Fellow Adventurer also found a Shield Half and gave it to me. I took them both to the Curator in Varrock Museum who confirmed they were genuine. The Curator gave me two Certificates. I should now give one to a Fellow
- Adventurer and take my Certificate to King Roald in Varrock Palace to collect my reward.
- Fellow Adventurer also found a Shield Half and gave it to me. We took them both to the Curator in Varrock Museum who confirmed they were genuine. The Curator gave us a
- Certificate each. I should now take my Certificate to King Roald in Varrock Palace to collect my reward.
- I searched the Phoenix Gang Headquarters and found what seems to be half of the Shield of Arrav. A
- Fellow Adventurer also found a Shield Half and gave it to me. I should take them both to the Curator in Varrock
- Museum to see if they're genuine.
- I searched the Phoenix Gang Headquarters and found what seems to be half of the Shield of Arrav. I should see if a Fellow Adventurer can find the other Shield Half and take them both to the Curator in Varrock Museum to see if they're genuine.
- Phoenix Gang. I can now search the Gang Headquarters for the Shield of Arrav.
- I searched the Phoenix Gang Headquarters and found half of the Shield of Arrav.
- A Fellow Adventurer found the other Shield Half and we took both Shield Halves to the Curator at the Varrock
- Museum who confirmed they were genuine.
- The Curator gave me and a Fellow Adventurer a
- Certificate each.
- I took my Certificate to King Roald in Varrock Palace and he rewarded me for helping to return the Shield of
- Arrav.

**`%phoenixgang < ^phoenixgang_joined [9]`**

- I also spoke to the Tramp in Varrock.
- According to him there is a criminal organisation known as the 'Black Arm Gang' down an alley near to him. I should speak to their leader, Katrine, about joining.
- To start this quest, I spoke to the Tramp in Varrock.
- He gave me the location of the Black Arm Gang HQ.
- He directed me to speak to Katrine in the gang HQ.
- He directed me to speak to Katrine in the Gang
- Headquarters.
- I spoke to Katrine in the Black Arm Gang Headquarters.
- She offered to let me join the gang in return for stealing two Phoenix Crossbows from the Phoenix Gang.
- With the help of a Fellow Adventurer, I was able to obtain these Crossbows. I should now return them to Katrine.
- With the help of a Fellow Adventurer, I was able to obtain a
- Key to the Phoenix Gang's Weapon Stash south east of the Blue Moon Inn. I should now be able to steal the Crossbows
- I should seek help by asking a Fellow Adventurer to infiltrate the Phoenix Gang.
- With the help of a Fellow Adventurer, I was able to obtain two Phoenix Crossbows. I gave them to Katrine and she allowed me to join the Black Arm Gang.
- I searched the Black Arm Gang Headquarters and found what seemed to be half of the Shield of Arrav. A
- Fellow Adventurer also found a Shield Half and gave it to me. I took them both to the Curator in Varrock
- The Curator gave me two Certificates. I should now give one to a Fellow Adventurer and take my Certificate to King Roald in Varrock Palace to collect my reward.
- Fellow Adventurer also found a Shield Half and gave it to me. We took them both to the Curator in Varrock
- The Curator gave us a Certificate each. I should now take my Certificate to King Roald in Varrock Palace to collect my reward.
- I searched the Black Arm Gang Headquarters and found what seems to be half of the Shield of Arrav. A
- I searched the Black Arm Gang Headquarters and found what seems to be half of the Shield of Arrav. I should see if a Fellow Adventurer can find the other Shield Half and take them both to the Curator in Varrock
- With the help of a Fellow Adventurer, I was able to obtain two Phoenix Crossbows. I gave them to Katrine and she allowed me to join the Black Arm Gang. I can now search the Gang Headquarters for the Shield of Arrav.
- I searched the Black Arm Gang Headquarters and found half of the Shield of Arrav.

**`%blackarmgang = ^blackarmgang_complete [4] \| %phoenixgang = ^phoenixgang_complete [10]`**

- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^blackarmgang_not_started` | 0 |
| `^blackarmgang_started` | 1 |
| `^blackarmgang_spoken_katrine` | 2 |
| `^blackarmgang_joined` | 3 |
| `^phoenixgang_not_started` | 0 |
| `^phoenixgang_started` | 1 |
| `^phoenixgang_read_book` | 2 |
| `^phoenixgang_spoken_reldo` | 3 |
| `^phoenixgang_spoken_baraek` | 4 |
| `^phoenixgang_spoken_straven` | 8 |
| `^phoenixgang_joined` | 9 |

</details>

## Objects you interact with

| loc | name | where |
|---|---|---|
| `questbookcase` | Bookcase | Palace (3212,3493) ×1 |
| `phoenixdoor` | Door | 52 tiles from Champions' Guild (underground) (3247,9779) ×1 |
| `phoenixshutchest` | Chest | Champions' Guild (underground) (3235,9761) ×1 |
| `phoenixopenchest` | Chest | script-spawned or not placed |
| `phoenixdoor2` | Door | 58 tiles from Champions' Guild (3251,3385) ×1 |
| `blackarmdoor` | Door | Champions' Guild (3185,3388) ×1 |
| `blackarmcupboardshut` | Cupboard | Champions' Guild (floor 1) (3188,3385) ×1 |
| `blackarmcupboardopen` | Cupboard | script-spawned or not placed |

## Items the quest checks for or takes

- Certificate (`arravcertificate`): taken, up to 1 at once
- Broken shield (`arravshield1`): checked
- Broken shield (`arravshield2`): checked
- Scroll (`intelligence_report`): checked
- Phoenix crossbow (`phoenix_crossbow`): checked
- Key (`phoenixkey2`): checked
- Book (`the_shield_of_arrav`): checked

## Rewards (quest-complete block)

- 600 × Coins

