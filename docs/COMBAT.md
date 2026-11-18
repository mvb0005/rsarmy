# Combat family ("Steel") — training curriculum

Status (2026-11-15): **phase 1 live as Duel Arena training** (`bots/crates/swarm/src/duel.rs`, `Job::Duelist`; control
file `"duelists": 20`). Defence is never trained, no shield worn. First measurement at levels 1–4: ~1,160 combat xp/h
per bot (fleet ~23k/h), 32 duels in 7 min, setup ~6 s + fight ~72 s per duel. At level 1 the max hit is 1, so this is
the floor: xp/h should grow with Strength. Compare against monsters before phase 3. Lessons:
- The engine drops an op on a player your client can't see (`OpPlayerHandler`: `rsbuf.hasPlayer`). After the duel
  teleport, partners can be ~25 tiles apart, so walk to within 8 tiles before challenging.
- Read "No movement" from varp 286 (`dueloptions`, bit 1) and don't accept until it's on. The blind once-per-pairing
  toggle sometimes didn't apply, so pairs started apart and stood idle. A duelist with nothing landing for 6 s walks
  to the arena middle, and with no known opponent (after a hot reload) tries the duelists within 3 tiles. Wins come
  from the `duel_win` screen: the kill message is one of 11 random lines. Before these fixes: ~580 xp/h per bot,
  most of the fleet idle. After: ~3.3k xp/h per bot (fleet ~59k/h) at combat 5–12 (2026-11-15).
- Take the opponent from the rule screen text (`duel_select_type:otherplayer`, "Dueling with: X"), not from the pairing
  board. A stale board entry left whole arenas of bots standing idle for a 60-minute duel timeout.

## Why
Body runes give 7.5 xp per essence, against 5 for air. Crafted from the Edgeville bank, that raises Runelord's
ceiling from 101k to 152k xp/h. Every runner who enters the body altar needs a **body talisman**, and they only come
from monster drops (content `scripts/drop tables/scripts/`):

| source | level | hp | body talisman |
|---|---|---|---|
| guard (`guard1`, Varrock ×9 near 3200,3456 / Edgeville ×6 / Falador ×5) | 21 | 22 | 3/128 (~1 in 43) |
| hill giant (`giant`, Edgeville dungeon ×12) | 28 | 35 | 2/128 (~1 in 64) |

The first target is **"farms Varrock guards safely"**, not high levels. With 20 fighters at about one guard kill a
minute each, the ~20 talismans the ferries need come in under an hour. That's cheap enough to give every ferry its
own talisman, so no porter relay is needed.

Death, law, nature, chaos and cosmic aren't worth it: death has no ruins on the map, and the others need
quests or Wilderness and maze runs for every runner (analysis 2026-11-15).

## Accounts
- 20 accounts, explicit names `"<Given> Steel"` (e.g. "Ada Steel"). This is its own list, not a founder added to
  `BASE_NAMES`, because `family_names()` deals given names by founder index and a new founder would reshuffle them.
- Staff level 0 like every bot (no `RSARMY_BOT_PATTERN`; making bots staff is a cheat).
- They go through the tutorial skip like other recruits, which gives (`tutorial.rs2:304-325`): bronze sword, bronze
  dagger, wooden shield, shortbow + 25 arrows, net, pickaxe, axe, tinderbox, shrimp, bread, starter runes, 25 coins.
  They start at Lumbridge (3222,3218).

## Mechanics the bot needs (verify each in source while building)
- Attack: `op_npc(2, nid)` (npc `op2=Attack`). Target dead = npc gone from the npc list, or hp bar at 0.
- Style: combat tab `IF_BUTTON` on `combat_hacksword:hack0..3` (scimitar/sword slash) or `combat_stabsword:stab0..3`,
  handled in `skill_combat/scripts/player/player_attackstyles.rs2` (`~set_attackstyle`). Map index → skill there.
- Hitpoints: stat 3, already tracked (`World::hurt_at`). Eat below ~50% hp, retreat and bank below 2 food.
- Loot: extend `events::loot_tick` with a whitelist (body talisman, coins, food; bones only once prayer matters).
- Death: respawn at Lumbridge, keeping the 3 most valuable items. Recovery = walk back and re-gear from the bank.
  Check `scripts/player/scripts/damage.rs2` for the exact rule.
- Random events already handled fleet-wide (`army::events_observe`).

## Curriculum (melee)
Combat xp is 4 per damage dealt in the chosen skill, plus 1.33 hp. Train **Attack first to unlock weapons, then
Strength (kill speed), then Defence**, keeping them within ~10 levels. Switch styles per the table:

| phase | levels (att/str/def) | where | monster (lvl, hp) | gear | food |
|---|---|---|---|---|---|
| 1 | 1→10 / 1→10 / 1→5 | Lumbridge east farm (chickens ×9 at 3200,3264), cows next door | chicken (1, 3), cow (2, 8) | starter bronze sword + wooden shield | none needed |
| 2 | 10→20 / 10→20 / 5→15 | Lumbridge goblins (×24 at 3200,3200), cows | goblin (2, 5), cow | iron scimitar (Zeke, Al Kharid, 112 gp) | shrimp/bread |
| 3 | 20→30 / 20→30 / 15→25 | Barbarian Village (×12 at 3072,3392), Edgeville monks (×4, 3008,3456) | barbarian (7, 14), monk (5, 15) | steel scimitar (400) + iron chain, helm, kite | trout (fished next door) |
| 4 **talismans** | 30+ / 30+ / 25+ | Varrock guards, Edgeville guards | guard (21, 22) | steel scimitar, steel/iron armour | trout/salmon |
| 5 | 40→ | Edgeville dungeon hill giants (body talismans + big bones) | hill giant (28, 35) | mithril scimitar (1040) | salmon |

Phase 4 entry can be tested lower (20/20/20 with iron) by watching deaths per hour. Guards have attack 19,
strength 18, and the bot retreats at low hp.

Gear cost per bot: iron set (scimitar, chainbody, full helm, kite) ~720 gp; steel set ~2,550 gp (base prices from
the obj configs, shop prices vary with stock). 20 bots on steel = ~50k gp. The fleet holds ~33k coins now. Guards
drop coins, and selling surplus runes to a shop is a possible gold source (to verify).

Hill giants: the Edgeville dungeon has a brass-key door (`area_edgeville/scripts/edgeville_dungeon.rs2`). Check
whether the giants can be reached without the key before planning phase 5.

## Support skills (after phase 4 works)
- **Fishing + cooking (food):** Barbarian Village fly-fishing spots (`freshfish` at 3104,3424 and 3110,3434) next to
  the permanent fire and the Edgeville bank. Fly fishing rod (5 gp) + feathers (2 gp) from Gerrant, Port Sarim. Start
  with net shrimp (starter net) to 20, then trout (20) / salmon (30). OSRS-wiki rates: ~13k xp/h at 20, ~25k at 30.
- **Smithing (gear):** bars from copper/tin/iron (the Varrock east mine is next to our existing bank route), smelted
  at a furnace, smithed at the Varrock west anvil. Platebodies give the most xp per bar (OSRS wiki: bronze ~50k
  xp/h, iron ~100k, steel ~150k). It only pays once gear demand exceeds what shops sell cheaply.
- Quests later, only if worth automating: **Waterfall Quest** = 13,750 Attack + 13,750 Strength (≈ level 30 in both,
  `quest_waterfall`), **Knight's Sword** = 12,725 Smithing (≈ 29, `quest_squire`, needs blurite from the ice
  dungeon), **Vampire Slayer** = 4,825 Attack. Grinding comes first because quest automation is expensive.

## PvP sparring (evaluated 2026-11-15)
Fighters can train on each other in the Wilderness, which starts at z=3520 (`area_wilderness/configs/wilderness_zones.dbrow`).
The level-1 strip north of Edgeville is ~30 tiles from the monastery.
- XP is the same 4 per damage, times a PvP bonus of 1 + (combat/20)/40, capped at 1.125 (`pvp/pvp_combat.rs2:131`).
  That's +2.5% at combat 20 and +5% at 40.
- In wilderness level N, players can only attack within N combat levels, so pairs at level 1 must match within 1.
- The first attacker gets skulled and loses every item on death. Spar with nothing to lose, and never fight to the death.
- Free healing: Edgeville monks heal 2 + 20% of max hp per "Can you heal me?" dialog (`monastery/scripts/monk.rs2`).

- Death respawns only at Lumbridge (3221,3218), fully healed (`player/scripts/death.rs2`). There is no Edgeville respawn.
- **Duel Arena (members; we are):** when a duel ends, *both* players are reset to full stats and teleported to the
  lobby next to the arena (3355–3379, 3267–3279), and the loser keeps every unstaked item
  (`minigames/game_duelarena/scripts/duel_arena_finish.rs2`: `~duel_reset_all` → `~stat_reset_all`). So fighting
  to the death costs nothing: no food, no monk trips, no Lumbridge walk. Overhead is the challenge plus two settings
  screens per duel. Al Kharid bank is nearby. Nurses also heal 12 hp per dialog (`heal.rs2`). **This turns PvP from
  a fallback into a candidate main method.** Measure duel xp/h against monsters in phase 2.

**Verdict without the Duel Arena: a fallback, not the main method.** A fighter's xp/h is capped by its own damage per second either way. NPCs
respawn at full hp for free, but a sparring partner's hp has to be refilled with food (≈1 trout per 28 xp) or monk
trips (walking + dialog downtime, roughly halving xp/h). PvP pays where NPCs are scarce, e.g. 20 fighters at 9
Varrock guards, or as a sink for fished food. The partner's defence is set by us, so accuracy can be high.

## Farm mode (live 2026-11-17, `bots/crates/swarm/src/farm.rs`)
The user moved the guard pack (~1,650 deaths at Falador with Defence 1) to cows and chickens. Control file:
`"duel_mode": "farm"`, `"hide_runners": 2`.
- **Split:** duelist names sorted, alternating: 10 fighters at the Lumbridge east cow field (10 cows, 3242-3264,
  3255-3298), 10 at the Lumbridge farm chickens (9, 3225-3235, 3297-3300). Leaving the guard camp, a fighter first
  banks its guard loot at Falador west (iron daggers, bones: up to 23 slots).
- **One npc per fighter.** Both pens are single-way combat (`player_combat.rs2`: "Someone else is fighting that." for 8
  ticks after another player's hit), so there's no pack stacking. A shared claim map (npc → fighter, 5 s expiry) gives each its own.
  An npc that's being fought by someone else is skipped for 10 s; one we can't reach (the field has trees and rocks inside) for 60 s.
- **Loot:** cow fighters pick up cow hides only (capped at 13), chicken fighters only feathers (they stack; kept for fishing).
  A loot tile clicked for 10 s without the item landing is skipped. Stale piles had all 10 cow fighters standing still.
- **Hide runners** (`Job::HideRunner`, recruited from surplus RC Miners): one holds the hide desk (`farm::HIDE_DESK`, on
  the shared trade engine `swarm::desk`) at (3253,3280). The holder is resolved from the roster each think (first runner
  at the desk with room; kept mid-turn) and stored in `Shared.desks`. A cow fighter with 10+ hides waits in line next to
  the desk and trades them over; on its turn it walks to the runner first (the server drops a trade request on a player
  outside the 15-tile view). The runner leaves for the Draynor bank with fewer than 13 free slots
  (rev 274 has no Lumbridge bank; Al Kharid has a toll gate; Varrock east is past the dark wizards).
- **Measured** (2026-11-17, 10-minute windows, 20 fighters at Attack ~23, Strength ~24, Defence 1): 177 chickens and
  85 cows killed per 10 min. Combat xp ~38k/h for the family (~1.9k/h per fighter, respawn-limited: cows respawn
  after 90 ticks, chickens after 50). Hides banked: 60 in the first 20 min after the desk fix (3 trips of 20). About 6 in
  10 cow kills end up as a carried hide. Feathers held after ~50 min: 6,963. **Deaths since the switch: 0.**

## Measurement
Per bot: xp/h per skill, kills/h, deaths/h, food used per kill, talismans per hour. Status json gets a `combat`
section (like `mining`), and the TUI gets a family view.

## Order of work
1. Accounts + fight loop on chickens/cows (no food): measure xp/h.
2. Style switching, eating, looting, death recovery; goblins.
3. Gold + gear purchases (Al Kharid scimitars, Varrock/Falador armour).
4. Guards: talisman farming → hand talismans to ferries → move the crafter to the body altar (separate change).
5. Fishing/cooking for food, then smithing.

Sources: training spots and smithing/fishing rates from the OSRS wiki ([F2P melee](https://oldschool.runescape.wiki/w/Free-to-play_Melee_training),
[F2P smithing](https://oldschool.runescape.wiki/w/Free-to-play_Smithing_training), [F2P fishing](https://oldschool.runescape.wiki/w/Free-to-play_Fishing_training)),
corrected against our rev-274 content (spawns, stats, drops, shops, quest xp). The 2004scape forum guides
([lostcity.rs](https://lostcity.rs/t/a-collection-of-2004scape-guides/8548)) refused automated fetches (403).
