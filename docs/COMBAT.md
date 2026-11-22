# Combat family ("Steel") — training curriculum

> **2026-11-21: Duel Arena dueling and the Falador guard pack (`guards.rs`, control `duel_mode`) were deleted as dead code** (`duel_mode` was `farm` since 2026-11-17, no activity in 24 h). The combat family farms the Lumbridge pens (`farm.rs`) between quests; `duel.rs` keeps the weapon ladder, styles and stats.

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

## Training plan from a fresh account (modelled 2026-11-18)
Goal: a fleet of fighters strong enough to solo the frozen-waste ice warriors (level 57) for nature talismans. That
needs roughly 50/50/45 in mithril or adamant. Below Defence ~30, every model run loses about one fight per kill there.

**The metric is per-bot xp/h × how many bots a method absorbs, plus tick ms at that count.** Model:
`bots/tools/combat-model.py`. It uses the engine's melee formulas, every npc config, map spawns and `multiway.csv`. It is
calibrated to the logged duels in `.tui/rcarmy.log` (1,209 duels: setup 7–11 s against 38–47 s of fighting). The model
gives 1,334 xp/h at att/str 0–4, against 1,364 derived from the logged fight times. At ~10 it gives 4,007, against ~4,500
derived and the ~3.3k/h per bot measured at combat 5–12 (above). Combat xp is 4 per damage in the
trained skill plus 1.33 hp. Overkill earns nothing, so a kill is worth hp × 5.33.

| tier (att/str/def, gear) | Duel Arena, naked partner at Def 1 | duel, partner at the same Def | best monster, per bot | bots one monster site absorbs |
|---|---|---|---|---|
| 1/1/1, bronze sword | 1.3k | — | 2.5k (imps, 6 spawns) | 3 |
| 10/10/1, iron scimitar | 4.0k | — | 5.3k (imps), 4.9k (cows) | 2–4 |
| 20/20/20, steel scimitar + iron | 8.9k | 6.1k | 9.5–10k (monks, Hazeel cultists, Canifis citizens) | 1–3 |
| 30/30/30, mithril scimitar + mithril | 11.6k | 8.0k | 12–13k (same) | 1–3 |
| 40/40/40, adamant longsword + adamant | 15.3k | 10.7k | 16–18k (same; Al Kharid warriors are multi-combat, 65k/h for the whole site) | 1–3 |

**What the table says:**
- **Per-bot xp/h is set by our own DPS, not by the method.** A Def-1 duel partner is as easy to hit as the weakest
  monsters. The Duel Arena gives 80–90% of the best monster rate at the same tier. The gap is the 7–11 s of setup per duel.
- **Monster sites saturate fast.** Respawns are 30–90 s and most sites are single-combat, so a site keeps only 1–7
  bots busy (`absorb` in the model). A fleet would need dozens of sites, each with its own claim map and routes. The
  Duel Arena absorbs any number of bots and needs no food or loot handling.
- **Unmeasured: the Duel Arena's tick cost at density.** Only 20 duelists have run there. Measure `scripts/ticks.sh`
  at 20, 50 and 100 before scaling.
- **Food doesn't speed up duels.** Fighting is already about 80% of the time. Allowing food would make each duel last
  longer and cut setup from ~20% of the time, a +25% ceiling. It costs about 1 food per 12 hp of extra fight, and no
  food is a real advantage. The real levers are:
  - weapon ladder and Strength first: the max hit goes 1 → 2 → 4 → 5 → 8 across the tiers;
  - cutting the 7–11 s setup (`tick-perfect`);
  - staying naked: armour only lowers the partner's accuracy.
- **Defence trains at about −30% in duels.** Defensive style earns Defence for damage dealt, but a partner who has
  trained Defence is 30% harder to hit. Monsters' Defence never changes, but the open low-Defence sites absorb only
  about 15 bots in all:
  - Edgeville monks (4 spawns);
  - Lumbridge cows (10);
  - goblins;
  - the Al Kharid warriors' multi pen (9, ~65k/h for the whole site).

  The table's other sites are closed to a fresh account: Entrana bans weapons and armour, Canifis needs Priest in
  Peril, and the Hazeel cultists' hideout is unchecked. So monsters can train Defence for one 20-bot cohort. For a
  1,000-bot fleet, Defence has to come from duels at −30%, plus quests. **Decided 2026-11-18** (ADR "Supplies v1"): Defence trails
  Attack/Strength by `duel::DEF_LAG` = 10 in every combat mode.
- The table filters out sites with heavy damage (over 400 hp/h) or kills slower than 3 minutes. The Mage Arena
  battle mages (always aggressive, Wilderness) top T30+ but absorb only 1 bot each.

**Quests: flat xp in large lumps**, worth 5–10× grinding per hour at low levels. Front-load them so the grind starts
at higher DPS. Combat gates come from each quest's journal and npc configs:

| quest | combat xp | fight needed | kit | Steels (2026-11-18) |
|---|---|---|---|---|
| Vampire Slayer | 4,825 Att | Count Draynor (34) | garlic, stake, hammer | 20/20 done |
| Waterfall Quest | 13,750 Att + 13,750 Str | none required, but Baxtorian's key crate (2589,9888) is ~8 tiles from 10 fire giants (86, aggressive below combat 172; journal: "fight level 84 giants"). None finished yet; 1 death | 6 air, earth and water runes (shops: ~1.6k/h; the mule has ~37M air), a rope (8 shops) | 4 started; `quest/waterfall.rs` |
| Death Plateau | 3,000 Att | none (Harold's dice game needs coins) | coins | no spec |
| Witch's House | 6,325 Hp | the experiment's four forms (19 → 53) in a row | food | no spec |
| Fight Arena | 12,175 Att | Khazard ogre (63), Bouncer (137); General Khazard (112) | food | no spec |
| Tree Gnome Village | 11,450 Att | Khazard warlord (112) | food | no spec |
| The Grand Tree | 18,400 Att | Black demon (172); Agility 25 | food | no spec |
| Dragon Slayer | 18,650 Str + **18,650 Def** | Elvarg (83: 120 hp, 70/70/70); 32 quest points | anti-dragon shield (free), ship parts, map pieces | Steels are near 27 QP |
| Holy Grail (after Merlin's Crystal) | **15,300 Def** + 11,000 Prayer | Black Knight Titan (120), Sir Mordred (39) | Excalibur (quest) | no spec |
| Nature Spirit (after Priest in Peril) | 2,000 Def + 2,000 Hp | ghasts | Crafting 18 | no spec |

Vampire Slayer, Waterfall and Death Plateau take a fresh account to about **Attack 34 / Strength 30**, so it starts
dueling with a mithril scimitar (Attack 20) at about 11k xp/h instead of 1.3k. None of the three is free, though:
- Vampire Slayer is a level-34 fight; the Steels won it at roughly 15/15.
- Waterfall's key crate sits next to the fire giants: it needs a giant-aware path or `quest::survive` food.
- Death Plateau needs coins for Harold's dice game.
Defence has only two large sources: Dragon Slayer and Holy Grail (34k xp, ≈ Defence 39), both behind
real fights. Until then, Defence comes from monsters.

**Proposed order for a fresh account:**
1. Tutorial.
2. Duel to ~15/15, then Vampire Slayer and Waterfall with a handed-over kit (Death Plateau once it has a spec): ~34/30/1.
3. Duel Attack and Strength to ~50/50 with the best scimitar the supply line provides.
4. Defence to ~30: it trails Attack/Strength by 10 throughout (`DEF_LAG`).
5. Fight Arena, Witch's House and Dragon Slayer as levels allow.
6. Frozen waste at ~50/50/45.

Monster sites, the Al Kharid warriors' multi-combat pen and the old phase table's guard camp remain the fallback if
the Duel Arena's tick cost turns out too high.

## Supplies: one demand book, buyers, the Quartermaster (design, 2026-11-18)
Fresh accounts should never walk to shops. Every kit, gear upgrade and food stack is ordered, bought by a few
**Buyers** and handed out at one desk. This extends what exists and is not a second system:
- `fleet.coin_need` and the Treasurer's coin_out desk;
- the Quartermaster kit desk (notes);
- the bar desk;
- the shared trade engine `swarm::desk`.

**Facts it rests on (content and engine):**
- **Shop restock:** one item per `stockrate` ticks while below the stock count (`World.ts:1193`), so a shop
  supplies about 6000/stockrate of an item per hour. Price is base × max(100, multiplier − (stock − base stock) ×
  delta) / 1000 (`shop.rs2` `calc_shop_value`). Buying below base stock gets dearer by delta per unit. Selling into
  overstock bottoms out at 10% of base.
- **Supply per hour, all shops combined:**

  | tier | supply |
  |---|---|
  | bronze | 20–120/h |
  | iron | 15–75/h |
  | steel | 7–30/h (steel scimitar 10/h, Al Kharid only) |
  | mithril | 1.5–4/h (mithril scimitar 1.5/h) |
  | adamant | 0.5–0.8/h; the platebody only at the Champions' Guild (32 QP) |
  | rune scimitar | not sold |
  | consumables | bread ~400/h, salmon 60/h (Ardougne), swordfish ~4/h and lobster ~5/h (Brimhaven), runes ~1.6k/h each, rope ~560/h |

  **A base stock of 0 never restocks.** Restock only tops up below the base count, so these come only from what
  players sell to the shop:
  - kiteshields and square shields of iron, steel and mithril (Falador);
  - amulets of strength and power (Brimhaven);
  - the Fishing Guild's lobster, tuna and swordfish (Fishing 68 to enter anyway).

  The Legends' Guild's swordfish (20 at 1 per 200 ticks, ~30/h) needs Legends' Quest. Shields and strength amulets
  have to be smithed or crafted. The frozen-waste gear model assumed a kiteshield and an amulet of strength, so it is
  slightly optimistic.

  So shops can kit the fleet through steel. Mithril and above at fleet scale has to be **smithed**: the fleet's iron
  smiths are at Smithing 52 and its best miner at Mining 56. The mithril scimitar needs Smithing 55 (2 bars), the
  platebody 68.
- **Gold:** the Treasurer holds 1.21M (thieving). Muled runes are no gold source: body and air runes have a base of
  3–4 gp, so a shop's 10% floor pays 0. An iron kit costs ~720 gp per bot and a steel kit ~2.5k, so 1,000 steel kits are
  ~2.5M: thieving has to keep running.

**Design:**
1. **Catalog** (generated, like the guides): `bots/data/shops.json`, built from every `.inv` (stock, stockrate), each
   shopkeeper's multipliers and delta, its npc spawn and the nearest bank.
2. **Demand book** in `Shared.fleet`: item → wanted count, with the requester. It generalises `coin_need` and
   `bar_need`. Sources:
   - quest kits, which quest specs declare (the quester's `wants` already lists them);
   - the gear ladder: a fighter whose Attack unlocks the next scimitar orders it;
   - food stock for fighters who fight monsters.
3. **Buyers** (`Job::Buyer`, a few accounts): each walks a circuit of shops (Varrock swords and armour, Falador maces
   and chains, Al Kharid scimitars and legs, Barbarian Village helms, Port Sarim runes and rope). At each shop it buys
   what the book wants while the price stays at or under base, so no buying below base stock. It banks on the
   circuit, and takes coins from the Treasurer through `coin_need`.
4. **Store:** the Quartermaster at the hub bank. Buyers deposit there and trade notes in. Requesters get a
   `ToPartner` desk load of notes and un-note at the bank. That's the Doric kit flow with any item list.
5. **Producers** for what shops can't supply at rate: smiths for mithril+ gear (a smithing job that fills the
   book), and fishers and cooks for food. They deliver to the same store.

**v1 is live (2026-11-18, `supply.rs`):** one Buyer, Zeke's scimitar ladder for the Steels, a handout desk at the Al
Kharid bank, and coins from the treasury. ADR "Supplies v1".

Open for v2: where the hub is (Falador west today, though the Duel Arena is at Al Kharid), how many
Buyers per circuit, and whether the quester's own shop trips (`quest::coins_for`, price table) move onto the book.
Other sessions edit `fleet.rs`, desks and the quester, so agree the seams first.

## Support skills (after phase 4 works)
- **Fishing + cooking (food):** Barbarian Village fly-fishing spots (`freshfish` at 3104,3424 and 3110,3434) next to
  the permanent fire and the Edgeville bank. Fly fishing rod (5 gp) + feathers (2 gp) from Gerrant, Port Sarim. Start
  with net shrimp (starter net) to 20, then trout (20) / salmon (30). OSRS-wiki rates: ~13k xp/h at 20, ~25k at 30.
- **Smithing (gear):** bars from copper/tin/iron (the Varrock east mine is next to our existing bank route), smelted
  at a furnace, smithed at the Varrock west anvil. Platebodies give the most xp per bar (OSRS wiki: bronze ~50k
  xp/h, iron ~100k, steel ~150k). It only pays once gear demand exceeds what shops sell cheaply.
- Quests: superseded by "Training plan from a fresh account" above (2026-11-18). The quester now exists, so quest xp
  comes first. **Knight's Sword** = 12,725 Smithing (≈ 29, `quest_squire`) feeds the smiths.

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
- **Prayer** (2026-11-21): every kill drops bones (`npc_combat.param` death_drop). Only in the respawn gap (no free npc
  to fight), a fighter takes the bones on its own confirmed kills' tiles (tracked for 55 s, inside the killer's 100-tick
  private window) and buries them (`bury_bone.rs2`: op1 on the held obj, one tick, 4.5 xp). It buries only the bones
  it picked up there (a counter), never quest bones (Demon Slayer keeps 25). Same loot rules: the 10 s stale-pile skip,
  barred tiles, and duel::tick never runs within 3 s of a trade window. Status: `duel.prayer_gained`, `duel.bots[].pray`.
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
