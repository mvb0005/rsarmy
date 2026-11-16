# Nature Spirit

> Generated from `quests/quest_druidspirit` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%druidspirit` (complete = `^druidspirit_complete` = 110) |
| quest points | 2 |
| journal title | Nature Spirit |

## Requirements found in code

- `stat(crafting) >= 18` in `[if_button,questlist:druidspirit]` (quests/quest_druidspirit/scripts/druidspirit_journal.rs2)
- reads other quests' progress: [priest](priest.md), [priestperil](priestperil.md) (often a prerequisite; check the journal)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`always`**

- After talking to Drezel in the temple of Saradomin I've agreed to look for a Druid called Filliman Tarlock.
- I've found a spirit in the swamp which I think might be
- Filliman Tarlock.
- I've communicated with Filliman using the amulet of ghostspeak.
- I managed to convince Filliman that he's a ghost.
- Filliman is looking for his journal to help him plan what his next step is.
- I've given Filliman his journal. I wonder what he plans to do now?
- I've agreed to help Filliman become a nature spirit.
- I need to find 'something from nature', 'something of faith' and 'something of the spirit-to-become freely given'.
- Filliman gave me a 'bloom' spell to cast in the swamp.
- With the bloom spell I can collect 'Something of nature.'
- I've been blessed at the temple by Drezel.
- I've cast the bloom spell in the swamp.
- I collected a Mort Myre Fungi.
- I mannaged to get all the required items that Filliman asked for.
- He says that he can cast the spell now which will transform him into a Nature Spirit.
- I entered Fillimans grotto as he asked me to.

**`%druidspirit = ^druidspirit_not_started [0]`**

- I can start this quest by speaking to Drezel in the
- Mausoleum beneath Paterdomus.
- This quest has the following requirements:
- The Restless Ghost
- Priest in Peril
- The following are also recommended:
- Level 18 Crafting

**`%druidspirit = ^druidspirit_started [5], ^druidspirit_entered_swamp [10]`**

- I need to look for Filliman Tarlock in the Swamps of Mort
- Myre. I should be wary of the Ghasts.

**`%druidspirit = ^druidspirit_failed_talk [15]`**

- I can't really communicate with this spirit.

**`%druidspirit = ^druidspirit_spoken_filliman [20]`**

- I think I need to convince this poor fellow Tarlock that he's actually dead!

**`%druidspirit = ^druidspirit_shown_mirror [25]`**

- Perhaps I should try to help Filliman to find his journal?
- I've found Filliman's journal, perhaps Filliman is still looking for it?

**`%druidspirit = ^druidspirit_given_journal [30]`**

- Filliman might need my help with his plan.

**`%druidspirit = ^druidspirit_received_spell [35]`**

- Filliman gave me a 'bloom' spell but I need to be blessed at the temple before I can cast it. I am supposed to collect
- 'something from nature'.

**`%druidspirit = ^druidspirit_blessed [40]`**

- I need to collect 'something of nature.'

**`%druidspirit = ^druidspirit_casted_spell [45]`**

- (no new text)

**`%druidspirit = ^druidspirit_picked_fungi [50], ^druidspirit_spoken_filliman2 [55]`**

- The Mort Myre Fungi was absorbed into the nature stone
- I think I have collected 'something of nature.'
- I have a Mort Myre Fungi, I hope this is what Filliman wanted.
- I need to find 'Something with faith'
- The spell scroll was absorbed into the spirit stone I think I have collected 'something of spirit-to-become freely given.'
- I need to find :
- 'Something of the spirit-to-become freely given.'

**`%druidspirit = ^druidspirit_performed_ritual [60]`**

- I managed to get all the required items that Filliman asked for.
- Filliman asked me to meet him in his grotto.

**`%druidspirit = ^druidspirit_entered_grotto [65]`**

- (no new text)

**`%druidspirit = ^druidspirit_full_transform [70]`**

- Filliman has turned into a nature spirit, it was an impressive transformation!
- Filliman says he can help me to defeat the ghasts.
- I have the silver sickle that Filliman asked me to get.
- I need to take this silver sickle back to Filliman.
- Filliman asked me to get a silver sickle.

**`%druidspirit = ^druidspirit_blessed_sickle [75]`**

- Filliman has blessed the silver sickle for me.
- I need to use the sickle to make the swamp bloom.

**`%druidspirit = ^druidspirit_casted_sickle_bloom [80]`**

- I cast the bloom spell in the swamp.
- Filliman said something about collecting 'natures bounty'.

**`%druidspirit = ^druidspirit_picked_sickle [85]`**

- I collected some bloomed items from the swamp.
- Filliman said something about a 'druid pouch' perhaps this will help with the ghasts.

**`%druidspirit = ^druidspirit_added_pouch [90]`**

- I collected some bloomed items from the swamp and put them into a druid pouch.
- Filliman asked me to kill three ghasts.

**`%druidspirit = ^druidspirit_killed_ghast1 [95]`**

- The druid pouch made a ghast appear which I attacked and killed.
- I've killed one ghast, I have another two to kill.

**`%druidspirit = ^druidspirit_killed_ghast2 [100]`**

- I've killed two ghasts now.
- I've killed two ghasts, I have another one to kill.

**`%druidspirit = ^druidspirit_killed_ghast3 [105]`**

- I've killed three ghasts now.
- I should tell Filliman that I've killed the three ghasts.

**`%druidspirit = ^druidspirit_complete [110]`**

- Drezel, a priest of Saradomin, asked me to look for the druid Filliman Tarlock in the swamps of Mort Myre. However
- Filliman had been slain and appeared as a ghost. After pesuading Filliman that he was in fact dead I helped him to make a transformation into a Nature Spirit.
- In return for this help Filliman blessed a silver sickle and showed me how to defeat the ghasts of Mort Myre.
- He also gave me some skill experience in crafting, hitpoints and defence.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^druidspirit_not_started` | 0 |
| `^druidspirit_started` | 5 |
| `^druidspirit_entered_swamp` | 10 |
| `^druidspirit_failed_talk` | 15 |
| `^druidspirit_spoken_filliman` | 20 |
| `^druidspirit_shown_mirror` | 25 |
| `^druidspirit_given_journal` | 30 |
| `^druidspirit_received_spell` | 35 |
| `^druidspirit_blessed` | 40 |
| `^druidspirit_casted_spell` | 45 |
| `^druidspirit_picked_fungi` | 50 |
| `^druidspirit_spoken_filliman2` | 55 |
| `^druidspirit_performed_ritual` | 60 |
| `^druidspirit_entered_grotto` | 65 |
| `^druidspirit_full_transform` | 70 |
| `^druidspirit_blessed_sickle` | 75 |
| `^druidspirit_casted_sickle_bloom` | 80 |
| `^druidspirit_picked_sickle` | 85 |
| `^druidspirit_added_pouch` | 90 |
| `^druidspirit_killed_ghast1` | 95 |
| `^druidspirit_killed_ghast2` | 100 |
| `^druidspirit_killed_ghast3` | 105 |
| `^druidspirit_nature_stone` | 0 |
| `^druidspirit_spirit_stone` | 1 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `mort_myre_gate_guard` | Ulizius | hide | Morytania (3444,3459) ×1 |
| `filliman_tarlock_spirit` | Filliman Tarlock | hide | not placed in maps (script-spawned) |
| `filliman_tarlock_ns` | Nature Spirit | hide | not placed in maps (script-spawned) |
| `ghast_invis` | Ghast | hide | Mort Myre Swamp (3457,3411) ×59; The Hollows (3473,3394) ×48; Morytania (3461,3437) ×29; River Salve (3413,3423) ×16; +23 more places |
| `ghast_vis` | Ghast | 30 | not placed in maps (script-spawned) |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `mortmyre_metalgateclosed_l` | Gate | Morytania (3444,3458) ×1 |
| `mortmyre_metalgateclosed_r` | Gate | Morytania (3443,3458) ×1 |
| `druidjump_loc` | Bridge | 54 tiles from Mort Myre Swamp (floor 1) (3440,3329) ×2; 52 tiles from Mort Myre Swamp (floor 1) (3440,3331) ×2 |
| `grotto_druidicspirit` | Grotto tree | 45 tiles from Mort Myre Swamp (3439,3338) ×1 |
| `grotto_door_druidicspirit` | Grotto | 46 tiles from Mort Myre Swamp (3440,3337) ×1 |
| `underground_rootwall_door` | Grotto | 50 tiles from Mort Myre Swamp (underground) (3442,9733) ×1 |
| `underground_rootwall_door_green` | Grotto | 50 tiles from Mort Myre Swamp (underground) (floor 1) (3442,9733) ×1 |
| `stonedisc_ds_faith` | Stone | 48 tiles from Mort Myre Swamp (3440,3335) ×1 |
| `stonedisc_ds_nature` | Stone | 47 tiles from Mort Myre Swamp (3439,3336) ×1 |
| `stonedisc_ds_spirit` | Stone | 47 tiles from Mort Myre Swamp (3441,3336) ×1 |
| `druidic_spirit_grotto` | Grotto | 43 tiles from Mort Myre Swamp (underground) (3441,9740) ×1 |
| `druidic_spirit_grotto_naturealtar` | Altar of nature | 43 tiles from Mort Myre Swamp (underground) (floor 1) (3441,9740) ×1 |
| `log_druidicspirit2` | Fungi on log | script-spawned or not placed |
| `branch_druidicspirit2` | Budding branch | script-spawned or not placed |
| `peartree_druidicspirit2` | A golden pear bush | script-spawned or not placed |

## Items the quest checks for or takes

- Druidic spell (`bloom_spell`): taken, up to 1 at once
- Druid pouch (`druid_pouch`): taken, up to 1 at once
- Druid pouch (`druid_pouch_empty`): taken, up to 1 at once
- Journal (`filliman_journal`): taken, up to 1 at once
- Mirror (`mirror`): checked
- Mort myre stem (`mortmyrebuddingstem`): checked
- Mort myre fungi (`mortmyremushroom`): taken, up to 1 at once
- Mort myre pear (`mortmyrepear`): checked
- Silver sickle (`silver_sickle`): taken, up to 1 at once
- Silver sickle(b) (`silver_sickle_blessed`): checked
- Clue scroll (`trail_clue_medium_anagram016`): checked
- A used spell (`used_bloom_spell`): taken, up to 1 at once

## Rewards (quest-complete block)

- 3000 crafting xp
- 2000 hitpoints xp
- 2000 defence xp

## Other xp given during the quest

- 2 agility in `[oploc1,druidjump_loc]`
- 15 agility in `[oploc1,druidjump_loc]`
- 30 prayer in `[queue,ghast_vis_reward]`

