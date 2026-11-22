# Body runes

> **2026-11-21: the talisman logistics below (guard-pack loot → collector → staging at Falador east, `body.rs`, `Desk::Collect`/`Stage`, control `body_talismans`/`talisman_collector`) were deleted as dead code** (off, no activity in 24 h). Body crafting itself, BankFerries carrying body talismans, and Rescue/Return are live. The rest of this doc is history.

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

## Step 2: the switch (done 2026-11-16 13:27, first body craft 14:00)
`bots/crates/swarm/src/site.rs` holds one `Site` per rune: talisman, rune, ruins/altar/portal, crafter spot, exit
landing, ferry bank + booth, route names. Control `"rune": "air" | "body"` (default air) picks it at runtime.
- Body facts (content): rune obj 559; temple arrival (2523,4838); portal lands (3050,3442); Edgeville booth (3095,3491),
  public side west (stand 3094,3491); crafter spot (2523,4833); queue `_altar_queue_body`. `Region::BodyAltar`.
- Routes (gen-routes): Edgeville bank ↔ body ruins / Varrock east / tower, Falador east → Edgeville, air exit → body
  ruins. New AVOID boxes: giant spiders, dark bears, brown bear, black knights (trimmed for the Monastery spot), and the
  whole wilderness (z ≥ 3520).
- At the flip: bots in the old altar leave by its own portal (the crafter crafts what it holds first); each BankFerry
  banks its air talisman and withdraws its staged body one at Edgeville (banks are per account); couriers deliver to
  Edgeville; the crafter walks to the body ruins and borrows a talisman through the rescue/return desks; the old
  site's runes go out on the crafter's next ferry trade.

**Lessons, each a live failure at the cutover:**
- `pub const` sites: every use is a fresh copy, so `std::ptr::eq(site(), &BODY)` never matched and every body-only
  branch was dead (ferries ended on recovery routes). Sites are statics; `tests/body_plan.rs` checks the plans offline.
- The rescuer pick never expired: Beryl (stuck at the wilderness ditch) held it while 22 ferries waited one portal
  away. Now: 2 min to deliver, then benched; help-call range 80 tiles.
- Runelord is at Rune Mysteries stage 2. With a body talisman in hand the quest branch sent him to the Duke for an
  air one. The quest branches never apply to the crafter.
- Two rune stacks (37k air + body) left 26 slots for essence. The old rune is muled at once, whatever the amount.

Result: 113k xp/h over the first 10 min (reload and mule aftermath; 201 of 232 trade cycles were the full 8 ticks,
tick 57 ms mean). Air was ~100k.

**More ferries (same day).** The Edgeville ↔ body ruins leg is 117 tiles each way (the river: via the Barbarian
Village bridge), air's was 82, so 24 ferries left the crafter waiting (trade queue 1-2). Ferry target in body mode is
miners/2 (cap 40). While `body_talismans` is `stage`, the collector stands at the site bank and idle miners are promoted
to ferries that wait there for a note (Ned collected 39: spares + new guard drops). Result: 36 ferries, **149k xp/h over
15 min**, 160 of 184 cycles 8 ticks, queue 4. The body altar queue starts directly north of the crafter and runs
clockwise (ferries arrive from the north).
