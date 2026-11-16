# Troll Stronghold

> Generated from `quests/quest_troll` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%troll_quest` (complete = `^troll_complete` = 50) |
| quest points | 1 |
| journal title | Troll Stronghold |

## Requirements found in code

- `stat(hitpoints) < 20` in `[ai_queue2,troll_champion]` (quests/quest_troll/scripts/troll_champion.rs2)
- `stat(thieving) < 30` in `[proc,troll_prison_guard_steal]` (quests/quest_troll/scripts/troll_stronghold_camp_guard.rs2)
- `stat(agility) < 15` in `[oploc1,troll_climbingrocks]` (quests/quest_troll/scripts/quest_troll.rs2)
- reads other quests' progress: [eadgar](eadgar.md) (often a prerequisite; check the journal)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%troll_quest = ^troll_not_started [0]`**

- I can start this quest by speaking to Denulth in his tent at the Imperial Guard Camp in Burthorpe after completing the Death Plateau Quest
- To complete this quest I need:
- Level 15 Agility
- I also need to be able to defeat a level 113 Troll
- Level 30 Thieving might be useful.

**`%troll_quest >= ^troll_started [10] & %troll_quest < ^troll_freed_godric [40]`**

- I promised Denulth that I would rescue Godric from the Troll Stronghold

**`%troll_told = ^true [1] \| inv_total(inv, death_climbingboots) > 0 \| inv_total(worn, death_climbingboots) > 0`**

- I got some climbing boots from Tenzing.

**`%troll_quest >= ^troll_defeated_dad [20]`**

- I have defeated the Troll Champion.

**`%troll_told = ^true [1]`**

- I have to defeat the Troll Champion to get past the Arena

**`%troll_accepted_challenge = ^true [1]`**

- I have accepted the Troll Champion's challenge.

**`%troll_quest >= ^troll_defeated_dad [20]`**

- I have to find a way to get into the Troll Stronghold
- I have found my way into the Troll Stronghold
- I have found my way into the prison.
- I have the prison key.
- I have to get into the prison
- I have to find a way to get into the prison

**`%troll_quest >= ^troll_freed_godric [40]`**

- I've rescued Godric and Mad Eadgar
- .
- I should return and tell Dunstan his son is safe.

**`%troll_quest = ^troll_entered_prison [30]`**

- I've rescued Mad Eadgar.
- I have to rescue Godric

**`%troll_quest = ^troll_complete [50]`**

- I talked to Dunstan and he gave me the Law Talisman as a token of thanks!
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^troll_not_started` | 0 |
| `^troll_started` | 10 |
| `^troll_defeated_dad` | 20 |
| `^troll_entered_prison` | 30 |
| `^troll_freed_godric` | 40 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `troll_champion` | Dad | 101 | 50 tiles from Death Plateau (2911,3612) ×1 |
| `troll_godric` | Godric | hide | Troll Stronghold (underground) (2827,10077) ×1 |
| `troll_prison_guard1` | Twig | 71 | Troll Stronghold (underground) (2832,10079) ×1 |
| `troll_prison_guard2` | Berry | 71 | Troll Stronghold (underground) (2832,10083) ×1 |
| `troll_eadgar` | Eadgar | hide | Troll Stronghold (underground) (2829,10083) ×1; Trollheim (underground) (floor 2) (2890,10086) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `troll_climbingrocks` | Rocks | Trollheim (2910,3686) ×2; Death Plateau (2856,3612) ×2; +3 more places |
| `troll_climbingrocks_top` | Rocks | Death Plateau (2859,3626) ×4 |
| `troll_climbingrocks_bottom` | Rocks | Death Plateau (2860,3626) ×4 |
| `troll_stronghold_arena_entrance_left` | Arena Entrance | 41 tiles from Death Plateau (2897,3618) ×1 |
| `troll_stronghold_arena_entrance_right` | Arena Entrance | 41 tiles from Death Plateau (2897,3619) ×1 |
| `troll_stronghold_arena_exit_left` | Arena Exit | 54 tiles from Trollheim (2916,3629) ×1 |
| `troll_stronghold_arena_exit_right` | Arena Exit | 55 tiles from Trollheim (2917,3629) ×1 |
| `troll_stronghold_entrance` | Secret Door | Troll Stronghold (2827,3647) ×1 |
| `troll_stronghold_exit` | Exit | Troll Stronghold (underground) (2823,10048) ×1 |
| `troll_pass_entrance` | Cave Entrance | Trollheim (2903,3644) ×2 |
| `troll_pass_exit` | Cave Exit | 48 tiles from Death Plateau (underground) (2906,10017) ×1; 44 tiles from Trollheim (underground) (2906,10036) ×1 |
| `troll_mad_eadgar_entrance` | Cave Entrance | Trollheim (2892,3672) ×1 |
| `troll_mad_eadgar_exit` | Cave Exit | Trollheim (underground) (2892,10072) ×1; Trollheim (underground) (floor 2) (2892,10072) ×1 |
| `troll_mountain_shortcut_climbingrocks1` | Rocks | Trollheim (2885,3683) ×2 |
| `troll_mountain_shortcut_climbingrocks2` | Rocks | Trollheim (2885,3684) ×2 |
| `troll_stronghold_door` | Stronghold | Troll Stronghold (2839,3689) ×1 |
| `troll_stronghold_stairstop` | Stone Staircase | Troll Stronghold (underground) (floor 1) (2852,10061) ×2; Troll Stronghold (underground) (floor 2) (2843,10051) ×2 |
| `troll_stronghold_stairs` | Stone Staircase | Troll Stronghold (underground) (2852,10061) ×2; Troll Stronghold (underground) (floor 1) (2842,10051) ×2 |
| `troll_stronghold_prison_door_closed` | Prison Door | Troll Stronghold (underground) (floor 1) (2848,10107) ×1 |
| `troll_celldoor_godric` | Cell Door | Troll Stronghold (underground) (2832,10078) ×1 |
| `troll_celldoor_eadgar` | Cell Door | Troll Stronghold (underground) (2832,10082) ×1 |
| `troll_eadgar_cooking_pot` | Fire | Trollheim (underground) (floor 2) (2893,10075) ×1 |

## Items the quest checks for or takes

- Climbing boots (`death_climbingboots`): checked
- Cell key 2 (`troll_key_eadgar`): taken, up to 1 at once
- Cell key 1 (`troll_key_godric`): taken, up to 1 at once
- Prison key (`troll_key_prison`): taken, up to 1 at once

## Rewards (quest-complete block)

- 1 × Law talisman

## Other xp given during the quest

- 1 agility in `[oploc1,troll_climbingrocks_top]`
- 1 agility in `[oploc1,troll_climbingrocks_top]`
- 1 agility in `[oploc1,troll_climbingrocks_bottom]`
- 1 agility in `[oploc1,troll_climbingrocks_bottom]`
- 1 agility in `[label,troll_mountain_rockstop]`
- 0.4 agility in `[label,troll_mountain_rockstop]`
- 0.4 agility in `[label,troll_mountain_shortcut]`
- 1 agility in `[label,troll_mountain_shortcut]`

