# Prince Ali Rescue

> Generated from `quests/quest_prince` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%princequest` (complete = `^prince_complete` = 110) |
| quest points | 3 |
| journal title | The Rescue of Prince Ali |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%princequest = ^prince_not_started [0]`**

- I can start this quest by speaking to Hassan in Al-Kharid Palace.

**`%princequest = ^prince_started [10]`**

- I started this quest by speaking to Hassan in Al-Kharid
- Palace. He told me I should speak to Osman the spy master.
- I should go and speak to Osman for details on the quest.

**`%princequest = ^prince_spoken_osman [20]`**

- Prince Ali has been kidnapped but luckily the spy Leela has found he is being held near draynor village. I will need to disguise the Prince and tie up his captor to free him from their clutches. To do this I should:
- Talk to Leela near Draynor Village for advice
- I have a duplicate of the key with me
- Get a duplicate of the key that is imprisoning the prince
- I have some rope with me
- Get some rope to tie up the Princes' kidnapper
- I have some skin paste with me
- Get something to colour the Princes' skin as disguise
- I have a skirt suitable for a disguise with me
- Get a skirt similar to his kidnapper as disguise
- I have a wig suitable for a disguise with me
- Get a Wig to help disguise the prince
- Prince Ali has been kidnapped but luckily the spy Leela has found he is being held near draynor village. I will need to disguise the Prince and tie up his captor to free him from their clutches.
- To do this I should:-

**`%princequest = ^prince_prep_finished [30]`**

- Before I can free Prince Ali, I need to deal with the Guard.
- Leela suggested I speak with the Guard to try and determine any weaknesses he might have.

**`%princequest = ^prince_guard_drunk [40]`**

- I also had to prevent the Guard from seeing what I was up to, by getting him drunk.
- The last thing I need to do is deal with Lady Keli.
- Leela suggested I use some Rope to tie her up.

**`%princequest = ^prince_tied_keli [50]`**

- With the guard disposed of, I used my rope to tie up Lady
- Keli in a cupboard, so I could disguise the Prince.
- I can now free Prince Ali. I'll need to make sure I give him his disguise when I do.

**`%princequest = ^prince_saved [100]`**

- I then used a wig, a skirt and some skin paste to make the prince look like Lady Keli so he could escape to his freedom with Leela after unlocking his cell door.
- I should return to Hassan to claim my reward.

**`otherwise`**

- I returned to Al-Kharid where Hassan rewarded me for my work.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^prince_not_started` | 0 |
| `^prince_started` | 10 |
| `^prince_spoken_osman` | 20 |
| `^prince_prep_finished` | 30 |
| `^prince_guard_drunk` | 40 |
| `^prince_tied_keli` | 50 |
| `^prince_saved` | 100 |
| `^prince_keymade` | 1 |
| `^prince_keyclaimed` | 2 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `lady_keli` | Lady Keli | hide | Jail (3128,3244) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `alidoor` | Prison Door | Jail (3123,3243) ×1 |

## Items the quest checks for or takes

- Wig (`blondwig`): checked
- Pink skirt (`pink_skirt`): checked
- Wig (`plainwig`): taken, up to 1 at once
- Bronze key (`princeskey`): checked
- Rope (`rope`): taken, up to 1 at once
- Paste (`skinpaste`): checked
- Yellow dye (`yellowdye`): taken, up to 1 at once

## Rewards (quest-complete block)

- 700 × Coins

