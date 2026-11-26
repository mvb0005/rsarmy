# Prayer: combat prayers at zero drain (Protect from Melee, attack, strength, defence)

User, 2026-11-25: "Ivo steel should be prayer flicking now that he has enough prayer. We need to start treating prayer
flicking as a very important mechanic to master." User, 2026-11-26: "Prayer flicking shouldn't cost anything, it is on a different cycle no?" and "Also we can flick the
combat prayers as well?" Code: `bots/crates/swarm/src/duel.rs` (`flick_frame`, `Flick`, `prayer_choice`,
`prayers_before_attack`), called on every read batch from `bin/rcarmy.rs` (the frame branch, outside the think gates) and
from `farm.rs` right before its first OPNPC2 on a target. Quest fights run the same controller (section 7). Every claim below was
read in the rev-274 source (`server/engine`, `server/content`, both on branch `rsarmy`). Re-verify it after an upstream
merge.

## 1. The mechanics (source)

### Drain
- **The drain is a player timer, not a per-tick counter.** Activating any prayer calls `settimer(prayer_drain, 5)` if the
  timer is not running (`content/scripts/skill_prayer/scripts/prayer.rs2:30-34`). The comment at line 31 says "first ones
  10 tick". The code sets 5, and the code is what runs.
- `gettimer` returns the clock the timer was **set at**, or -1 when no timer exists (`engine/src/engine/script/handlers/PlayerOps.ts:906-920`).
  So `gettimer < 1` means "not running", and an activation never restarts a running timer.
- **Deactivating the last active prayer clears the timer** (`prayer.rs2:39-44`, `~prayers_are_active` at 117-133).
- **The timer fires** in `processPlayers` when `currentTick >= clock + 5` and the player `canAccess()`
  (`engine/src/engine/entity/Player.ts:945-961`). `setTimer` sets `clock = currentTick` (`Player.ts:928-939`).
- **On each fire** (`prayer.rs2:163-181`):
  - `counter += effect × 5`. Protect from Melee's effect is 12 (`skill_prayer/configs/prayers.enum`).
  - If `counter >= max(resistance, 60)`, it subtracts `counter / resistance` points.
  - Resistance is `60 + 2 × prayer bonus` (`player/scripts/equip.rs2:156`). It is 60 at bonus 0.
  - So held Protect from Melee costs **1 point per 5 ticks** (3 s): 20 points a minute, about 2 minutes from 43 points.
  - The counter persists across toggles. It only grows when the timer fires.
- **A prayer on for fewer than 5 ticks, then off, costs 0.** The timer never fires.
- **Off then on in the same packet batch also costs 0, with no tick unprotected.** Both buttons run in one
  `processClientsIn`: off clears the timer and on sets a fresh one at `currentTick`. The varp is 1 again before the npcs
  run.
- **Done every ≤ 5 ticks, this keeps the prayer up permanently for 0 points.** This is what the bot does (section 2).
- At 0 points, `stat_sub` → `~prayer_deactivate_all` turns every prayer off (`prayer.rs2:175-179`).
- `prayer_checks` refuses activation below 1 point (`prayer.rs2:1-18`).
- Death also runs `~prayer_deactivate_all` (`player/scripts/death.rs2`).

### The button
- **Button:** `prayer:prayer_protectfrommelee` = **component 5623** (`content/pack/interface.pack:5624`, line `5623=…`).
- **Varp:** `%prayer14` = **varp 97** (`pack/varp.pack`, `97=prayer14`; `skill_prayer/configs/prayer.varp:60-62`, `transmit=yes`).
- **The script** (`skill_prayer/scripts/prayers/protectfrommelee.rs2:1-31`):
  - It runs `if_close`, then `p_finduid(uid)`. That fails unless `canAccess()`, i.e. not protected and not busy
    (`PlayerOps.ts:78-91`, `Player.ts:825-831`). A toggle sent while delayed or with a modal open is therefore dropped.
  - Line 6 (`%prayer14 = %prayer14`) re-sends the unchanged varp.
  - When it runs, `@activate_…` calls **`p_clearpendingaction`** (line 9) → `clearPendingAction` → `clearInteraction` +
    `closeModal` (`Player.ts:969-972`, `PathingEntity.ts:563-569`). That nulls the player's `target`, which **stops
    our attack**. The walk queue is kept.
  - **Every toggle batch must therefore re-send OPNPC2 after the buttons.** Our swing timer is `%action_delay`
    (`skill_combat/scripts/player/player_melee.rs2:8-11`), so a re-op costs no attack tick.
- Prayer level 43 is checked against `stat_base(prayer)` (line 24). Below it, the script opens a mesbox.

### The other combat prayers (2026-11-26)
- **Ids:** prayer index i (0-14, `skill_prayer/configs/prayers.constant` order) is varp `%prayer<i>` = **83 + i**
  (`pack/varp.pack`) and button **5609 + i** (`pack/interface.pack`). Protect from Melee is i = 14 (97 / 5623).
- **Levels** (`prayers.dbrow`; no prayer is members-only in rev 274):

  | kind | tier 1 | tier 2 | tier 3 |
  |---|---|---|---|
  | defence | Thick Skin 1 (i 0) | Rock Skin 10 (3) | Steel Skin 28 (9) |
  | strength | Burst of Strength 4 (1) | Superhuman Strength 13 (4) | Ultimate Strength 31 (10) |
  | attack | Clarity of Thought 7 (2) | Improved Reflexes 16 (5) | Incredible Reflexes 34 (11) |

  Each tier deactivates the other tiers of its kind (`prayer_deactivate`). The multipliers are 105 / 110 / 115 %
  (`player_combat_stat.rs2:213-227`).
- **Drain effect** (`prayers.enum` `prayer_drain_effects`): tier 1 = 3, tier 2 = 6, tier 3 = 12, Protect = 12. Three tier-3
  prayers held drain 36 × 5 = 180 per fire, i.e. **3 points every 5 ticks**.
- **Every button script** is the same shape as Protect from Melee's: `if_close`, `p_finduid`, `p_clearpendingaction`
  (all 15 in `skill_prayer/scripts/prayers/*.rs2`).
- **The bonus is applied when the button runs.** Activate and deactivate both end in `~player_combat_stat` ("THIS IS VERY
  IMPORTANT", `prayer.rs2:36,49`), which recomputes `%com_maxhit` and the attack/defence rolls. That happens in
  `processClientsIn`. Our roll (`player_melee_attack`, processPlayers) and the npc's (processNpcs) both read the values left
  at the end of it. So **off then on in one tick reads as on for both rolls**: a prayer that is off for part of
  processClientsIn costs nothing.
- **The one exception is a re-arm split over two ticks** (3 prayers, next section). Whatever is off in the first tick is
  off for that tick's rolls.
- **What `closeModal` closes** (`Player.ts:760`):
  - the weak queue (only skilling loops and dialogs use it; nothing in combat);
  - an open main, chat or side modal, with their close triggers;
  - a paused dialog script.
  - In a fight, that means a level-up message box, which is harmless. The bank and trade windows are the reason for the
    `main_if` guard.
- **Packet budget:** `IfButtonHandler` returns true for any visible button, so every button counts toward the 5 USER_EVENTs
  per tick, even one whose script fails.
  - A one-tick re-arm of k prayers is 2k buttons + OPNPC2. k = 2 is exactly 5; k = 3 would be 7.

### When an npc's melee hit is checked
- The engine order per tick is `processWorld` → **`processClientsIn`** (every packet; IF_BUTTON scripts run right here,
  `IfButtonHandler.ts:31-34`) → **`processNpcs`** → **`processPlayers`** (queues, timers, interactions) → … →
  `processClientsOut` (`engine/src/engine/World.ts:351-415`).
- **A button read in tick T is live for the npcs' attacks in tick T.**
- **The npc attack** (`skill_combat/scripts/npc/npc_combat.rs2:56-75`, `npc_default_attack`): when `%npc_action_delay <=
  map_clock`, the npc plays `anim(%com_defendanim)` on us and `npc_anim(attack_anim)`, then calls `~npc_meleeattack`.
- `~npc_meleeattack` → `~playerhit_n_melee` (`npc_combat_melee.rs2:20-48`) does these in order:
  - sets `%npc_action_delay = map_clock + attackrate`;
  - **checks `%prayer14` now** (`~check_protect_prayer`, `player/player_combat_stat.rs2:230-234`) and zeroes the damage;
  - `queue(combat_damage_player, 0, $damage)`, which lands in the same tick's `processPlayers`.
- **There is no melee hit delay, and the anim, the protection check and the hitsplat all happen in the same tick.**
  Turning it off after that tick is free.
- **First attack:** an npc we hit first retaliates after a **flinch**: `%npc_action_delay = map_clock + attackrate / 2`
  (`npc_combat.rs2:20`). That happens only when it was not already fighting (`npc_retal_ready`, `npc_combat.rs2:308-311`).
- **After that it attacks exactly every `attackrate` ticks** while in range.
- **Detecting an attack from the anim:** the attack seq has priority 6 and the npcs' block seqs have the default 5
  (`_unpack/225/all.seq`; `Npc.ts:470-479` only replaces an anim of lower or equal priority). So our hit landing in the
  same tick never masks the attack anim.
- Anims reset every tick (`PathingEntity.ts:613-616`).

### Packet order within a tick
- `decodeIn` reads at most **5 USER_EVENT packets per tick** (IF_BUTTON, OPNPC, OPHELD, MOVE_GAMECLICK; `ClientGameProtCategory.ts:6`).
  The rest wait for the next tick.
- The re-arm batch is 3 (button, button, OPNPC2).
- Server messages are encoded as they are written (`NetworkPlayer.ts` `writeInner` → `sendTo`). So the varp written by
  our button in `processClientsIn` of T reaches us **before** PLAYER_INFO(T). The varp we hold when frame T arrives is
  what the npc saw in T.

### Npc attack styles (`bots/data/npc_attack.json`, 2026-11-26)
- `bots/tools/gen-npc-combat.py` writes `{npc: [style, attackrate, [attack seqs]]}` for every npc with an Attack op.
- **Style:** an npc with no ai script of its own runs `[ai_opplayer2,_] npc_default_attack`, which is melee
  (`npc_combat.rs2:4`). It is ranged or magic when one of its own `ai_opplayer2` / `ai_applayer2` / `ai_queue*` scripts
  (by name or `_category`, plus the same file's labels and procs they call) fires `npc_rangeattack` / `playerhit_n_ranged`,
  or `npc_cast_spell*` / `playerhit_n_magic`. Both melee and another style is `mixed`.
- At 2026-11-26: 464 melee, 35 ranged (Death Plateau's rock throwers 1101-1105 and 1130-1134), 15 magic (dark wizards
  172/174), 10 mixed.
- **The protect prayer per style** (`check_protect_prayer`, `player_combat_stat.rs2:230-234`): melee `%prayer14`
  (Protect from Melee, 43), ranged `%prayer13` (Protect from Missiles, i 13, button 5622, level 40), magic `%prayer12`
  (Protect from Magic, i 12, button 5621, level 37). Each deactivates the other two (`prayers.dbrow`), so a set holds one.
  A mixed npc, or a level below its protect, gets the offensive set (attack + strength + defence).
- **Seqs:** `param=attack_anim` plus every `npc_anim(...)` in those scripts. Dad has two: `troll_attack` 284 and his
  knockback `troll_treetrunk_attack` 1158 (`troll_champion.rs2` `ai_opplayer2`).

### Our pens' npcs
| npc | id | attackrate | attack seq | source |
|---|---|---|---|---|
| giant (hill giant, Edgeville dungeon) | 117 | 6 | `giant_attack` = 128 | `content/scripts/_unpack/225/all.npc:3198-3226`, `pack/seq.pack:129` |
| hobgoblin_unarmed (Wilderness mine) | 122 | 4 (no param; `skill_combat/configs/combat.param:76-79` default) | `hobgoblin_attackunarmed` = 164 | `all.npc:3379-3401`, `seq.pack:165` |

## 2. The controller (duel.rs)
**Primary path:** keep the fight's prayers up for the whole fight, and re-arm the drain timer once per 5-tick drain period
(every 4 frames, which leaves 1 tick of slack). Nothing is drained, and no tick goes unprotected.

### Which prayers (`prayer_choice`, by base Prayer and the npc's style)
- **The protect for the npc's style, at its level** (melee 43, missiles 40, magic 37; `npc_attack.json`): that protect,
  plus the best attack and best strength prayer. Defence is left out, because the protect already zeroes every hit.
  The protect is the anchor of the 3-prayer re-arm.
- **Otherwise:** the best attack, strength and defence prayer.
- Examples:
  - Prayer 27: improved + superhuman + rockskin.
  - Prayer 31: improved + ultimate + steelskin.
  - Prayer 34+: incredible + ultimate + steelskin.
  - Ivo, Ned and Wyn (43) at the giants: protect + incredible + ultimate.
- At most 3 prayers.

### The batches (`FlickCmd`; every batch = its buttons, then OPNPC2 on our target **last**)
- **`Set`:** turns on or off the prayers that differ from the wanted set. Buttons flip, so it only names prayers in the
  other state. All 15 varps are tracked.
- **`Rearm`** (1-2 prayers): all off, then all on. That is ≤ 4 buttons + OPNPC2 = ≤ 5, in one tick.
- **3 prayers:** 2 × 3 + 1 = 7 is over the cap, so the re-arm takes two ticks:
  - **`Prep`:** the two non-anchor prayers off, then OPNPC2.
    - The anchor (Protect, or else the defence prayer) stays on through the tick and keeps the timer running.
    - It also guards the npc's roll in that tick.
  - **`Arm`**, the next frame: anchor off (now all are off, so the timer clears), then anchor on (a fresh timer), then the
    other two on, then OPNPC2. That is 5 packets.
  - **Prep is timed off our swing, and always leaves a tick of slack.** The last arm was sent at frame A, so its timer
    fires at tick A+6.
    - Prep goes out at A+2 (read A+3) when that tick can't hold a swing of ours:
      - our own attack anim is in this frame (a swing at tick s shows in our PLAYER_INFO block of frame s, and the next
        is ≥ s+4); or
      - the predictor says no swing then.
    - Otherwise it goes out at A+3 (forced). The Arm is then read by A+5.
    - The predictor:
      - On the current target: the phase from its splats. A splat at frame h is a swing at tick h-1; the interval is the
        shortest recent one.
      - On a new target: no swing before `last swing on any npc + interval`, since `%action_delay` runs across targets.
    - The anim's seq is learnt from confirmed swings (the anim in the frame before a splat on our target), e.g. 390.
    - **Measured:** a Prep forced at A+4 (Arm read at A+6, zero slack) drained 1-3 points whenever a frame came late.
  - So the attack and strength prayers are off only in a tick with no roll of ours.
- **First attack of a fight:** the farm's first OPNPC2 on a new target goes out right after `prayers_before_attack`'s `Set`.
  The prayers are therefore on in the tick that attack is read, even if the first swing rolls in it.
  - It runs in the same frame as `flick_frame`, after it. It takes the frame only if `flick_frame` sent nothing.
  - If the last fight's Off was sent the frame before and is still in flight, the Set is built on the Off's result. Our
    packets are read in send order.
  - Before this, 3-30 % of swings were unboosted: the first swing of each fight, because the prayers went on a frame after
    the farm's attack.
- **After a kill, a 3-frame grace** keeps the set up and re-arms it as usual (no OPNPC2 without a target), waiting for the
  farm's next target. If it comes, nothing flips for its first swing. Off only after the grace.
- **Measured live** (unboosted-swing lines: own anims, varps around the swing, recent batches): every miss mid-fight was
  gone once Prep replied to our own anim. The rest were a new target's first swing landing on a forced Prep, or on an Off
  that took the frame from the pre-attack Set. Those two rules above fix them.
- **Fight extent:** our target within 10 tiles in the pen, from the farm's first op on, so the walk to it is included.
  - A melee npc on us with no target of ours counts only for a set that includes Protect. A boosts-only set would just
    cancel the loot walk.

### Rules
- **Never toggle with a main window up** (trade, bank). The buttons' `if_close` would shut it.
- **Never stack a batch on one in flight.** Buttons flip, so a batch the server dropped would invert the next.
  - `pre_attack` waits a frame instead.
  - The handover's prayers-off works from the state the in-flight batch leaves.
- **Bury and eat (`p_delay`) drop the buttons read in the next tick.** The farm sends them only on a frame right after an
  arm (`Flick::may_delay`), and the flick skips the frame after. Below a third of hp, the bot eats at once.
- **Hot reload:** every fighter turns its prayers off at the handover, because nothing re-arms during the 1-3 s gap. The new
  process turns them on again, which is free.
  - **Measured:** each deploy cost a 3-prayer Steel 2-3 points before this. There were about 12 deploys on 2026-11-26.
- **Altar stop (farm.rs `altar_plan`):** under half prayer, a fighter prays at the nearest ground-floor altar (loc 409:
  Lumbridge church 3243,3205 or Varrock church 3253,3486).
  - It goes from anywhere on the surface or in the Edgeville dungeon, the pen itself included (since 2026-11-26 evening).
    Before that it went only on a food trip or from a no-food pen. A flicking fighter eats ~0 food, so it never took a
    food trip: Kit Steel sat at the giants on 1/37 points.
  - One try per 10 min.
  - Points never come back otherwise. A fighter above half keeps its deficit (Ada 26/30, Pip 26/39) until it drops under
    half or dies (death runs `~stat_reset_all`, `player/scripts/death.rs2:39`).
- **Never drink a potion in a flick batch's frame**, since the OPHELD would take one of the tick's 5.
- **Fallback (consistency first):**
  - A batch whose varps didn't come out as expected is retried only after 2 frames.
  - After 3 misses in a row, the buttons pause for 5 frames.
  - **A drained point with any boost up, or a pause, turns the boosts off for 100 frames** (Protect only). Points don't
    come back (there is no altar stop yet), so the boosts fall back to off, not "hold".
  - Protect stays up meanwhile. That is mode `hold`, which drains like held.
- **Prayer points:** a re-arm costs 0 but needs 1 point (`prayer_checks`). Below 8 points the bot drinks a carried prayer
  potion (143/141/139/2434).
- **Restoring points:** banks restore nothing in rev 274. Only an altar (`skill_prayer/scripts/altar.rs2`, used by the altar
  stop) or a potion does.

### Status
- The `FLICK <bot>:` line is logged every 5 min per fighter with pen time. It also goes to `rcarmy.json` under
  `duel.flick.<name>`. Fields:
  - `mode`, then `prayers <set> (on <now>)`;
  - blocked and unprotected npc hits;
  - `points a→b/level`: stat 5's current level at the window's first frame and now (json `points_start`, `points`);
  - drained pts (/h): every point lost, read from stat 5 each frame. The drain that empties the points also turns every
    prayer off in that tick, so the counter doesn't require a prayer to be on in the frame that shows the loss;
  - dmg/h, kills/h, food/h;
  - `swings N dmg/swing D max M`;
  - `boosted a/b (x misses on a first swing, y pre-attack)`;
  - `interval <ticks>:<count> …` (slow after a batch n);
  - toggles, drops, lag.
- "Slow after a batch" counts swing intervals longer than the window's shortest that had a flick batch read inside them.
- Modes: `flick` (re-armed within 5 ticks), `hold` (paying), `off`, `disabled` (control off).
- The counts restart when the control `flick` or `flick_offense` setting flips, so there is one window per A/B arm.
- The first 30 batches or swings of a process log a `FLICK probe f<frame> <cmd> on <set> want <set> pts … swing (tick, nid)
  my_anim …` line.

### Switching
- `SWARM=swarm scripts/swarm.sh ctl '{"flick":"off"}'`: no fighter uses any combat prayer.
- `'{"flick_offense":"off"}'`: Protect only (43+). The other Steels then use none.
- `"on"`, or removing the key, turns it back on.

## 3. Measured
**Probe (2026-11-26 ~02:55 UTC, Ivo Steel at the hill giants, first deploy 5ede2ea):**
- `On` was sent on frame 471825. The varp read 1 from the next frame on.
- `Rearm` went out on frames 829, 833, …, 857 (exactly every 4).
- `Off` came on 859, the frame the kill dropped the target, and the next `On` on 866 (the next giant).
- Points stayed at **43 through the whole 34-frame fight** (about 7 timer intervals held).
- The kill completed, so the OPNPC2 after each batch keeps the attack going.

Server tick at the time: p50 500 ms, p95 653 ms, 15/100 ticks over budget at 484 players (`scripts/ticks.sh 100`).

## 4. A/B on the live server (2026-11-26 03:39-04:34 UTC, Ivo Steel at the Edgeville dungeon hill giants)
The arms ran as ON, OFF, ON, switched with the control `flick` setting:
- ON: 03:39-03:50, then 04:16-04:34.
- OFF: 03:50-04:16.

Rune gear trips (supply.rs Guild route) and loot hand-offs kept Ivo out of the pen a lot, so rates are per **pen-hour**
(time inside the giants' zone). Pen time was 17 min ON and 9 min OFF, short of the planned 20 each. Other agents'
reloads split ON into 5 windows; each window's last cumulative `FLICK` line was summed (scratchpad `flick_ab.py`).

| per pen-hour | flick off | flick on (re-arm) |
|---|---|---|
| hits checked against us | 90 (all unprotected) | 162 (all blocked) |
| damage taken | **144 hp/h** | **0** |
| prayer points drained | 0 | **0** (42 points all along; 344 toggles, 0 dropped, 1 frame lag) |
| kills | 119/h | 112/h (2nd ON arm alone, with the rune sword: 84-108/h over the window) |
| food eaten | 0 | 0 |

- **Gear:** the rune sword arrived at 03:57, during OFF. The first ON arm used the mithril scimitar; OFF and the second
  ON arm used the rune sword. Kill rates match within noise. **Flicking costs no kills: the OPNPC2 re-send works.**
- **Food:** 0 in both arms. 144 hp/h of damage against about 60 hp/h of regen leaves a net loss of about 84 hp/h when
  unprotected. That is roughly 28 shrimps per pen-hour once he dips under the 2/3-hp eat line; ON needs none.
- **The one lost point** (43 to 42) happened before the A/B, between the 02:55 probe and 03:12, in windows a reload
  discarded.
- **Server tick at the end:** p50 119 ms, p95 159 ms, p99 208 ms, 0/100 over budget at 484 players (`scripts/ticks.sh 100`).

## 5. Combat prayers A/B (2026-11-26 10:54-12:00 UTC, all 20 Steels, build 41972db3d603, no reloads inside the arms)
There were three 22-minute arms: ON (every prayer), PROT (`flick_offense: off`, so Protect only), and OFF (`flick: off`).
Per-swing numbers come from our targets' hitsplats.

| | ON | PROT / none | OFF |
|---|---|---|---|
| swings | 2,970 | 4,097 | (Ivo 135) |
| damage per swing, fleet | **4.04** | 3.51 (+15.3 % for ON) | |
| max hit | +1 for 17 of 20 Steels (Ivo 12 vs 10) | | Ivo 10 |
| swings with attack + strength up | **96.1 %** (2,834 / 2,950; 95 of the 116 misses are a new target's first swing) | | |
| swing intervals | 4: 2,452 · 5: 10 · 6-8: 6 | the same mix (7 = eating) | Ivo 4: 121 |
| prayer drained | **0 for all 20** | 0 | 0 |
| Ivo hits blocked / dmg/h / kills/h | 89 / 0 / 77 | 144 / 0 / 69 | 0 / 69 / 75 |

- **Flicking costs no swing time.** Every swing interval is 4 ticks, which is the scimitar and sword attack rate, both
  flicking and not.
- The longer intervals are eats (an eat adds 3 ticks: 7) and retargets.
- Kills/h moves with pen time, altar trips and loot runs (±30 % between arms), so damage per swing is the measure.
- Server tick per arm (p50 / p95 ms at 484 players, 0 ticks over budget):
  - ON: 130 / 172;
  - PROT: 122 / 164;
  - OFF: 124 / 174.

### What it cost on the way (the bugs, all fixed)
Before the fixes, prayer points fell from full to 0 for Bo, Pip, Vic and Zed, and to 1-6 for Ada, Rex and Ula, over about
3 h of deploys. The causes were:
- the handover gap;
- zero-slack Prep;
- flips on top of dropped batches.

The altar stop refilled the drained Steels within 10 minutes (Ada, Bo, Gus, Pip, Ula, Vic, Wyn and Zed were back to full by
11:00).

## 6. "Steel Skin stays on, and the points aren't full" (2026-11-26 19:10-19:45 UTC)
User: "I notice the bots leave Steel Skin on, and some of them are not at full prayer points. Does Steel Skin not drain?"
- **Steel Skin is the anchor of the 3-prayer re-arm.** It is the one prayer held through `Prep`. In `Arm`, it is turned off
  (and since the boosts are already off, that clears the timer) and back on in the same processClientsIn. So it is never
  off at a tick boundary, which is by design.
  - Probes of that build show `Prep {off: boosts}` then `Arm {anchor: 512 (steelskin)}` every 4 frames, for Pip, Ada and Gus.
  - A status line that falls on the frame after a Prep reads `(on steelskin)`, about 1 time in 4.
- **The 3-prayer re-arm leaves every prayer off at one moment.** The Arm's anchor-off button runs after Prep's two
  offs, so `~prayers_are_active` is false and `cleartimer` runs (`prayer.rs2:39-44`, 117-133). The anchor-on that follows
  sets a fresh timer (30-34, `Player.ts:928-939`). The timer fires only at `clock + 5` (`Player.ts:945-961`), and the
  5-event cap applies only to handled USER_EVENTs (`NetworkPlayer.ts:94,167`). The Arm is 4 buttons + OPNPC2 = 5. It is sent
  only once the varps show the Prep landed (`on == anchor`).
  - **Decision: keep all 3 prayers.** Dropping Steel Skin, or going to 2 prayers, would fix nothing: nothing drains.
- **Measured: 0 drain.** Every fighting Steel's points were flat over 18 min before the deploy (19:10-19:28). The only
  changes were level-ups (+1 for Bo and Fen), and Lux's altar trip (0 to 38). There were 0 `FLICK DRAIN` lines.
- **Where the points went:** earlier, in processes whose logs are gone (§5's bugs, the handovers before the prayers-off
  fix). A counter can't see that. Points don't regenerate, and the altar stop never fired at a food pen or in the dungeon.
- **Fixed:**
  - the altar stop (above);
  - the counter. It now counts any drop of stat 5, including the one to 0, whose frame already reads all prayers off. It
    also logs the window's `points a→b`.
- **After the deploy** (build 54124d2, 19:31-19:53 UTC, 22 min, 20 Steels):
  - The handover cost 0 points for all 17 Steels with a pre-deploy reading.
  - Kit Steel went to the Varrock church from the giants 3.5 min after the deploy (`ALTAR praying at 3253,3486 (prayer
    1/37)`) and came back on 37/37.
  - The new counter caught 2 drains, 6 points in all: Ned 43→40 and Fen 22→19, each a 3-prayer fire (36 × 5 = 180 = 3
    points). Every other Steel was flat. That is about 0.8 points/h a Steel across the fleet.
  - Per swing: 2.98-5.20 damage (fleet ≈ 4.1). Swings with the boosts up: 88/88 for Ned down to 231/342 for Fen, who died
    at the hobgoblins at 19:50. Typically 95-98 %.
- **Fen's drain:**
  - The Prep landed (Steel Skin only).
  - The next frame was a low-hp eat's busy frame, so step skipped the Arm.
  - The farm's first attack on a new target then ran `pre_attack`. Its diff Set turned the boosts back on without
    re-arming, and the timer fired.
  - **Fix:** `pre_attack` now does a full re-arm whenever it fits: everything that's on goes off, then the set goes on. That
    is 4 buttons + OPNPC2 from a landed Prep.
- **Ned's drain:** nothing was sent for 8 frames after a `pre` Set, on the frame the quester's death handling took over.
  The cause is not yet known. Every `FLICK DRAIN` line now also lists step's last skipped frames and why (`in flight`,
  `window`, `busy`, `paused`).


## 7. Quest fights (2026-11-26)
User: "I notice the quest combat isn't flicking." The controller ran only for the farm's target in a pen. A questing Steel
is a `Duelist` too, so `flick_frame` ran for it, but it saw no fight outside a pen and turned every prayer off. Troll
Stronghold's own `Do::Prayer` turned Protect on for the generals and held it: the two fought each other.
- **The target:** `duel::quest_target`, set every frame in rcarmy's frame branch while the Steel is questing:
  - the quest executor's attack (an op2 `OpNpc`, i.e. `Do::Kill` / `KillAny` / `Fight` / `Clear`; or an op2 `OpNpcId`);
  - or, while the step waits (`Do::Kill`'s "something is hitting us", where auto-retaliate fights it), an attackable npc
    facing us in reach.
  - Nothing else counts. The buttons' `p_clearpendingaction` would cut a hop's loc op or a walk.
- **Anywhere, the same batches:** the buttons, then OPNPC2 on the quest's npc (the buttons also clear an auto-retaliate).
  Same re-arm schedule, same zero drain, same fallbacks. The protect follows the npc's style (section 1).
- **No double control:** `Do::Prayer` and `Cond::Varp` are deleted. No quest spec toggles a prayer.
- **A quest dialog blocks the buttons.** Outside a fight, an open chat on a questing Steel is the quest's dialog (Dad's
  "I'll be going now."), and `if_close` would shut it. Nothing toggles until it closes, so the set stays up (and may pay a
  fire) through it. Inside a fight a chat is a level-up box, closed as on the farm.
- **The end of the fight:** the usual 3-frame grace, then every prayer off.
- **Eats:** a quest eat or cure (`role::survival_tick`) sets `g_busy_frame`. Its `p_delay` drops the next tick's buttons,
  so the flick skips that frame.
- **First swing:** there is no pre-attack hook in the quest executor. The prayers go on a frame after its first OPNPC2,
  before the npc's first retaliation (a flinch of `attackrate / 2` ticks, section 1).
- **Status:**
  - The `FLICK` line also logs for quest fights (`N min in quest fights`; json `quest_fight_min`). Damage and food count in
    a fight too, not only in a pen.
  - Each quest fight logs one `FLICK quest fight npc <type> · <s> · prayers <set> (on <now>) · points a→b/level · blocked
    · unprotected · hits · dmg · food` line, once its prayers are off again (or 30 frames on).
- **Tests:** `a_quest_fight_drives_the_flick_controller` (Dad: Set then a Prep + Arm every 4 frames, each batch ending in
  OPNPC2 on Dad, Protect up at every tick, 0 drain; no button while the dialog is open; all off after; the fight's line),
  `quest_target_only_for_attacks_and_waits`, `npc_styles_from_content`.
