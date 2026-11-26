# Prayer: Protect from Melee and the zero-drain re-arm

User, 2026-11-25: "Ivo steel should be prayer flicking now that he has enough prayer. We need to start treating prayer
flicking as a very important mechanic to master." Code: `bots/crates/swarm/src/duel.rs` (`flick_frame`, `Flick`),
called on every read batch from `bin/rcarmy.rs` (the frame branch, outside the think gates). Every claim below was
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

### Our pens' npcs
| npc | id | attackrate | attack seq | source |
|---|---|---|---|---|
| giant (hill giant, Edgeville dungeon) | 117 | 6 | `giant_attack` = 128 | `content/scripts/_unpack/225/all.npc:3198-3226`, `pack/seq.pack:129` |
| hobgoblin_unarmed (Wilderness mine) | 122 | 4 (no param; `skill_combat/configs/combat.param:76-79` default) | `hobgoblin_attackunarmed` = 164 | `all.npc:3379-3401`, `seq.pack:165` |

## 2. The controller (duel.rs)
**Design call (2026-11-25):** the brief asked for 1-tick windows predicted from the attack anim. The source shows a
strictly better primary path:
- **Keep the prayer up for the whole fight and re-arm it every 4 frames** (`Rearm` = button, button, OPNPC2 in one batch).
- That gives full protection on every tick, for every attacker, flinch or not, and 0 points.
- It needs no phase prediction, so a missed anim, a second attacker or a retarget can't let a hit through.

The schedule, and the margin it leaves:
- On is sent on frame f and read at tick f+1. The timer is due at f+6, in `processPlayers`.
- The re-arm sent on f+4 is read at f+5.
- A re-arm one tick late, read at f+6 in `processClientsIn`, still resets the timer before it fires. That is 1 tick of slack.

The attack anim is still parsed. It feeds the accounting: a hit is *blocked* when varp 97 was 1 in the frame of the
attack, otherwise *unprotected*.

Rules:
- **On:** base Prayer ≥ 43, ≥ 1 point, control `flick` not `"off"`, in a pen, and either our farm target is a melee npc
  (table above) within 3 tiles, or a melee npc facing us is within 2.
- **Off:** as soon as none of that holds.
- **Never toggle with a main window up** (trade, bank). The button's `if_close` would shut it.
- **Fallback (consistency first):**
  - A toggle whose varp didn't flip is retried only after 2 frames.
  - After 3 drops in a row, toggles pause for 5 frames.
  - Meanwhile the prayer simply stays on. That is mode `hold`, which drains like held. Nothing is drunk.
- **Prayer points:** a re-arm costs 0 but needs 1 point. Only a dropped re-arm can drain.
  - Below 8 points, the bot drinks a carried prayer potion (143/141/139/2434).
  - With none carried, it keeps re-arming (still 0 points) down to 1 point.
  - At 0 the server turns everything off, and the bot fights unprotected, which is the no-prayer behaviour.
- **Restoring points:** banks restore nothing in rev 274. Only an altar (`skill_prayer/scripts/altar.rs2`, `oploc1` on
  `_prayer_altar` locs) or a potion does. **Needed later:** a prayer-potion supply (Herblore: ranarr + snape grass,
  Prayer 38 in rev 274) or an altar stop on the food trip.

### Status
- **`FLICK <bot>: mode … · blocked · unprotected · drained pts (/h) · dmg/h · kills/h · food/h · toggles drops lag`**:
  logged every 5 min per fighter with pen time. It also goes to `rcarmy.json` under `duel.flick.<name>`.
- Modes:
  - `flick`: re-armed within the last 5 ticks;
  - `hold`: up, but past a re-arm, so it may drain;
  - `off`;
  - `disabled`: control off.
- The counts restart when the control `flick` setting flips. That gives one window per A/B arm.
- The first 30 toggles of a process log a `FLICK probe f<frame> <cmd> varp <0|1> pts <n> att <n>` line.

### Switching
- `SWARM=swarm scripts/swarm.sh ctl '{"flick":"off"}'` turns it off for every fighter.
- `'{"flick":"on"}'` (or removing the key) turns it on.
- Any Steel reaching Prayer 43 starts automatically.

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
