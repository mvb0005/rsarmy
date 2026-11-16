# Dwarf Cannon

> Generated from `quests/quest_mcannon` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%mcannon` (complete = `^mcannon_complete` = 11) |
| quest points | 1 |
| journal title | Dwarf Cannon |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%mcannon = ^mcannon_not_started [0]`**

- I can start this quest by speaking to the Commander of the Black Watch. He is defending an area north-west of the Fishing Guild against goblin attack.

**`%mcannon = ^mcannon_tasked_with_fixing_railings [1]`**

- I have spoken to the Commander, he recruited me into the Black Guard and asked me to help the dwarves.
- I have repaired all the broken railings,
- I should report back to the Commander.
- My first task is to fix the broken railings in the dwarves defensive perimeter.

**`%mcannon = ^mcannon_tasked_with_checking_guard_tower [2]`**

- I went to the watchtower where I found some dwarf remains.
- I should take them back to the Commander.
- The Commander has asked me to check up on his guards at the watchtower to the South of his camp.

**`%mcannon = ^mcannon_tasked_with_finding_goblin_cave [3]`**

- I gave the remains to the Commander.
- He sent me to find the Goblin base.

**`%mcannon = ^mcannon_tasked_with_finding_gilobs_son [4]`**

- I found the Goblin's base.
- Next I need to find the Dwarf child.

**`%mcannon = ^mcannon_return_to_dwarf_commander [5]`**

- I have rescued the dwarf child and sent him back to the
- Commander.
- I need to speak to the Commander again.

**`%mcannon = ^mcannon_tasked_with_fixing_cannon [6]`**

- The Commander has asked me to fix the multicannon.

**`%mcannon = ^mcannon_inspected_cannon_first_time [7]`**

- (no new text)

**`%mcannon = ^mcannon_has_repaired_cannon [8]`**

- I've fixed the broken multicannon,

**`%mcannon = ^mcannon_tasked_with_speaking_to_nulodion [9]`**

- The Commander asked me to find Nulodion the Cannon Engineer, he needs to know what ammunition the multicannon fires.

**`%mcannon = ^mcannon_return_to_dwarf_commander_with_notes [10]`**

- I've spoken to Nulodion,
- He gave me an ammo mould and notes,

**`%mcannon = ^mcannon_complete [11]`**

- I've helped the dwarves keep out the Goblins, and found the remains of their friend.
- I fixed the cannon and got a mould for the Commander.
- I can now buy a multicannon from Nulodion as a reward.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^mcannon_not_started` | 0 |
| `^mcannon_tasked_with_fixing_railings` | 1 |
| `^mcannon_tasked_with_checking_guard_tower` | 2 |
| `^mcannon_tasked_with_finding_goblin_cave` | 3 |
| `^mcannon_tasked_with_finding_gilobs_son` | 4 |
| `^mcannon_return_to_dwarf_commander` | 5 |
| `^mcannon_tasked_with_fixing_cannon` | 6 |
| `^mcannon_inspected_cannon_first_time` | 7 |
| `^mcannon_has_repaired_cannon` | 8 |
| `^mcannon_tasked_with_speaking_to_nulodion` | 9 |
| `^mcannon_return_to_dwarf_commander_with_notes` | 10 |
| `^cannon_decay_length` | 2500 |
| `^cannon_stage_none` | 0 |
| `^cannon_stage_base` | 1 |
| `^cannon_stage_stand` | 2 |
| `^cannon_stage_barrels` | 3 |
| `^cannon_stage_full` | 4 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `nulodion` | Nulodion | hide | Dwarven Mine (3011,3453) ×1 |
| `lawgof2` | Dwarf Commander | hide | Kingdom of Kandarin (2571,3463) ×1 |
| `dwarfchildtw1` | Dwarf youngster | hide | not placed in maps (script-spawned) |
| `mcannonguard` | Dwarf | 10 | Dwarven Mine (3016,3448) ×8; Kingdom of Kandarin (2564,3456) ×4 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `multicannon_base` | Cannon base | script-spawned or not placed |
| `multicannon_stand` | Cannon stand | script-spawned or not placed |
| `multicannon_barrels` | Cannon base | script-spawned or not placed |
| `dwarf_multicannon1` | Dwarf MultiCannon | Dwarven Mine (3009,3442) ×1 |
| `broken_multicannon` | Broken MultiCannon | Kingdom of Kandarin (2577,3461) ×1 |
| `mcannoncave` | Cave Entrance | Fishing Guild (2622,3392) ×1 |
| `mcanmudpile` | Mud pile | Fishing Guild (underground) (2621,9796) ×1 |
| `mcannondoor` | Door | Dwarven Mine (3015,3453) ×1 |
| `mcannondoor1` | Door | Kingdom of Kandarin (2576,3461) ×1 |
| `mcannoncrateboy` | Crate | Kingdom of Kandarin (underground) (2571,9850) ×1 |
| `mcannonplain` | Railing | Kingdom of Kandarin (2560,3460) ×31; 41 tiles from Baxtorian Falls (2553,3478) ×2; +6 more places |
| `mcannonrailing1` | Railing | Kingdom of Kandarin (2556,3475) ×1 |
| `mcannonrailing2` | Railing | Kingdom of Kandarin (2558,3472) ×1 |
| `mcannonrailing3` | Railing | Kingdom of Kandarin (2557,3464) ×1 |
| `mcannonrailing4` | Railing | Kingdom of Kandarin (2559,3462) ×1 |
| `mcannonrailing5` | Railing | Kingdom of Kandarin (2564,3460) ×1 |
| `mcannonrailing6` | Railing | Kingdom of Kandarin (2572,3460) ×1 |

## Items the quest checks for or takes

- Ammo mould (`ammo_mould`): taken, up to 1 at once
- Coins (`coins`): taken, up to 750000 at once
- Cannonball (`mcannonball`): checked
- Railing (`mcannonrailing1_obj`): taken, up to 1 at once
- Dwarf remains (`mcannonremains`): taken, up to 1 at once
- Tool kit (`mcannontoolkit`): checked
- Nulodion's notes. (`nulodions_notes`): taken, up to 1 at once
- Cannon base (`twpart1`): taken, up to 1 at once
- Cannon stand (`twpart2`): taken, up to 1 at once
- Cannon barrels (`twpart3`): taken, up to 1 at once
- Cannon furnace (`twpart4`): taken, up to 1 at once

## Rewards (quest-complete block)

- 750 crafting xp

## Other xp given during the quest

- `multiply(scale(%npc_combat_xp_multiplier, 1000, scale(200, 100, $damage_capped` /10 ranged in `[proc,cannon_fire]`
- 1.2 crafting in `[label,attempt_repair]`

