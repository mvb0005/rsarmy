# Tree Gnome Village

> Generated from `quests/quest_tree` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%treequest` (complete = `^tree_complete` = 9) |
| quest points | 2 |
| journal title | Tree Gnome Village |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%treequest = ^tree_not_started [0]`**

- I can start this quest by speaking to Bolren at the center of the Tree Gnome maze, West of Port Khazard
- I need to be able to defeat a level 112 Warlord
- I spoke to King Bolren who told me that one of their orbs of protection has been stolen by Khazard troops.

**`%treequest > ^tree_started [1]`**

- I spoke to Montai. The orb was in the Khazard stronghold
- North of the battlefield, but it was secure in there.

**`%treequest = ^tree_started [1]`**

- Commander Montai, North of the maze, can help me get it

**`%treequest > ^tree_spoken_montai [2]`**

- I brought Montai logs to help fortify their defences.

**`%treequest = ^tree_spoken_montai [2]`**

- I need to bring Montai logs to fortify their defences

**`%treequest > ^tree_given_logs_montai [3]`**

- Now their defences were secure, they were ready to use the
- Gnome Ballista to break through the enemy defences.

**`%treequest = ^tree_given_logs_montai [3]`**

- I should speak to Montai again and see what to do next

**`%treequest > ^tree_finding_trackers [4]`**

- I found the three trackers and used their coordinates to fire the ballista straight into the Khazard stronghold.

**`%treequest = ^tree_finding_trackers [4]`**

- I need to head into the Battlefield and find the three Gnome trackers who have the firing coordinates and then fire the ballista!

**`%treequest > ^tree_ballista_fired [5]`**

- With the stronghold breached by ballista fire, I was able to make my way inside and recover the orb of protection.

**`%treequest = ^tree_ballista_fired [5]`**

- With the Khazard stronghold exposed I should get inside and retrieve the gnomes' orb of protection.

**`%treequest > ^tree_retrieved_orb [6]`**

- I returned the orb to King Bolren, but while I was busy getting it the Khazard troops invaded the village and stole the remaining two orbs before heading north.

**`%treequest = ^tree_retrieved_orb [6]`**

- I should return the orb to King Bolren immediately

**`%treequest > ^tree_returned_first_orb [7]`**

- After a fierce battle I defeated the warlord who'd stolen the orbs, and reclaimed them for the gnome people.

**`%treequest = ^tree_returned_first_orb [7]`**

- I should retrieve the two remaining orbs from the warlord

**`%treequest > ^tree_defeated_warlord [8]`**

- I returned them to King Bolren, and was rewarded for all of my help to the Gnome people in recovering the orbs.

**`%treequest = ^tree_defeated_warlord [8]`**

- I should return them now to King Bolren where they belong

**`%treequest = ^tree_complete [9]`**

- I can now use the gnome's spirit tree to teleport around the world to places that are linked to the spirit tree!
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^tree_not_started` | 0 |
| `^tree_started` | 1 |
| `^tree_spoken_montai` | 2 |
| `^tree_given_logs_montai` | 3 |
| `^tree_finding_trackers` | 4 |
| `^tree_ballista_fired` | 5 |
| `^tree_retrieved_orb` | 6 |
| `^tree_returned_first_orb` | 7 |
| `^tree_defeated_warlord` | 8 |
| `^elkoy_entrance_coord` | 0_39_49_8_56 |
| `^elkoy_maze_coord` | 0_39_49_19_23 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `khazard_warlord` | Khazard warlord | 112 | Underground Pass (2457,3302) ×1 |
| `tracker1` | Gnome | hide | Battlefield (2502,3261) ×1 |
| `tracker2` | Gnome | hide | Battlefield (2524,3257) ×1 |
| `tracker3` | Gnome | hide | Battlefield (2496,3235) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `catabow` | Ballista | Battlefield (2508,3210) ×1 |
| `khazard_stronghold_door` | Door | Battlefield (2502,3250) ×1 |
| `khazzacklowwall` | Crumbled wall | Battlefield (2509,3253) ×1 |
| `chestclosed_khazard` | Closed chest | Battlefield (floor 1) (2506,3259) ×1 |
| `chestopen_khazard` | Open chest | Underground Pass (2468,3314) ×1 |

## Items the quest checks for or takes

- Orb of protection (`orb_of_protection`): checked
- Orb of protection (`orbs_of_protection`): checked

## Rewards (quest-complete block)

- 11450 attack xp
- 1 × Gnome amulet

