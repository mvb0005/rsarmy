# Release: the bots that arrive with each Season 1 feature

Status (2026-11-28): plan. The user left the open calls to Claude ("I trust you to answer those questions") and
ruled that the tick is not a gate yet ("we still don't need to worry about tickrate until I say so").
A feature unlocks when its toll is paid and its branch is merged into `release` (WORKS.md, skill `engine-change`).

## Decisions
1. **An unlock releases both a crew and recruits.** The crew is existing bots that move onto the feature. The
   recruits are new accounts that backfill the jobs the crew left.
2. **100 recruits per unlock**, 500 over Season 1 (about 1,000 bots in all; the world's connection cap is 2,000).
   - The owner house gets 60, and each of the other four houses gets 10.
   - Castle Wars: 20 to each of the five houses, since every house plays it and four paid for it.
3. **No tick gate for now.** Each wave still records the mean tick before and after, as a number, not a condition.
4. **A wave arrives as one filmed scene**: the muster at the house's seat, with the leader and steward speaking.
   The login gate staggers the logins on its own (about 2 a second).
5. **Recruits start in their house's curriculum**, not in the new content. They reach the feature by levelling, as
   the crew did. A recruit idle for 24 hours gives its seat back.

## Per feature
| Feature (owner) | Crew at unlock | Recruits |
|---|---|---|
| Blast Furnace (Charter) | 6-8, one station each: stoker, pumper, pedaler, fixer, 2-4 loaders; the ore couriers as today | Charter 60, others 10 each |
| Farming (Greenwardens) | all Wardens, as a planting cycle inside woodcutting, a quarter at the patches at a time; seeds traded from the Oath | Wardens 60, others 10 each |
| Slayer (Iron Oath) | the 20 Steels, moved over a few at a time (control `slayer: N`) | Oath 60, others 10 each |
| The Abyss (Ninth Altar) | 6 miners at a time through the miniquest, then pouches for every miner | Altar 60, others 10 each |
| Castle Wars (all) | 20 a side from every house, one game at a time | 20 to each house |

The Iron Oath's 60 is the largest relative change (22 members today). Its recruits enter as shift fighters at the
recruit pens, kitted by the Charter (the shift-kit path), and become Steels as they pass the combat gates.

## Build
- `bots/tools/release.py unlock <work>`: checks the Work is Paid and the user has approved it, creates the Bot CRs
  (`rsarmy.dev/recruit`, faction label; names from each house's naming pattern, 12 characters or fewer), stages the
  muster scene, and marks the Work Unlocked. Dry run by default. Runs as an ops Job, not on the host.
- The recruit path already exists for the Unbanked's founding band (annotated Bots join the roster of the pod that
  owns their group); `bots-import.py` creates the accounts.
- Crew automation is each feature's own bot work (the specs' "Bots" sections).
