# Body runes

Air gives 5 xp per essence and body gives 7.5. Runelord (level 81) crafts air at about 98k xp/h on an 8-tick trade
cycle. At the same cycle, body raises that to about 150k xp/h. The user picked body over mind on 2026-11-16: mind is
only 5.5 xp, and we have no mind talismans.

| | air (now) | body |
|---|---|---|
| ruins | 2452 at (2984,3291), south of Falador | 2457 at (3052,3444), south of Edgeville |
| inside | altar 2478 (2843,4833), exit portal 2465 (2841,4828) | arrive (2523,4838), altar 2483 (2524,4831), exit portal 2470 (2523,4825) |
| ferry bank | Falador east (3013,3356): about 65 tiles to the ruins | Edgeville (booths 3095–3098, 3489–3493): about 46 tiles |
| courier leg | Varrock east to Falador east: about 240 tiles | Varrock east to Edgeville: about 160 tiles |

Sources: content `skill_runecraft/configs/runecraft.dbrow` (`runecraft_body`: level 20, experience 75) and `maps/`.

## Step 1: talismans (done 2026-11-16)
The Steel guard pack farmed body talismans into their own banks at Falador west: 46 overnight, 50 by collection time.

The user's plan was for one account to collect all of them as notes (`cert_body_talisman`, obj 1447) and then
distribute them. That is `bots/crates/swarm/src/body.rs`, driven by the control file:
```json
"talisman_collector": "Ned Steel", "body_talismans": "collect" | "stage" | "off"
```

**collect**
- Every fighter deposits its talismans at the Falador west bank and withdraws them as notes.
- It then trades them to the collector there (`Desk::Collect`, owned by the collector).
- All 18 givers handed over within a few minutes, at 3 s per trade.

**stage**
- The collector walks to the Falador east bank, where the BankFerries loop (route `fal_west_bank_to_fal_east_bank`).
- It hands one note to each ferry with nothing staged (`Desk::Stage`, owned by the ferry).
- The ferry banks the note; a deposit un-notes it. Staged ferries are listed in `.tui/body-staged.json`.

**Lessons, each a live failure:**
- A giver whose notes sit in the open trade window no longer "holds" them. The fight tick then closed the window as
  a leftover duel screen, so a fighter in a trade counts as a giver.
- Mid-trade, the fighter plan must return "stay put". Returning None let the guard plan walk the collector off,
  which closed the window.
- A loaded ferry (27 essence plus its talisman, 28 slots) can't take a note, and the server closes the trade. Pick
  ferries with a free slot, and cancel the staging ferry's pending withdrawal.
- Mark a ferry staged when the trade completes, not after it deposits. Otherwise the collector picks the same ferry
  again: Olivine got about 8.
- The staging ferry must not also take the miners' bank desk.

## Step 2: the switch (next)
Bank pipeline at Edgeville, routes and approach tiles for the body ruins, altar and portal, an altar queue, and a
local-engine test of the trade cycle at the body altar. Then a `"rune": "air" | "body"` control flag. At the switch:
- ferries swap talismans at the bank;
- Runelord moves last: mule his runes first, and don't move him mid-recovery.
