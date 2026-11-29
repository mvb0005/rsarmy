# Castle Wars: Season 1 feature spec (The Unbanked)

> **RULING (user, 2026-11-27):** "the factions can be ignored mostly for this. There should be an autofill portal
> that auto balances teams on start, and each bot should look to maximise points." Teams are balanced at the start by
> the Guthix (autofill) portal, not by house. Every bot plays to maximise its own points (flag captures, kills,
> defence, supplies). Missing models may be imported from a later cache. **The Unbanked train** (combat), and
> Oathbreaker gets them armour and weapons by trading with other houses.

## Season 1 scope (feature owner, 2026-11-27)

This section **replaces section 3** (the subset), the tiers of section 4, and the size and exit criterion of
section 5. Sections 1 and 2 (research, rev-274 inventory) stand, with the corrections below. Open questions 1–3
are closed by the rulings: runtime locs, NPC spawns and zone config are fine, imports are allowed at the real site,
and the factions are mostly ignored (every bot plays for its own points; games score for nobody's house).

**Rule of thumb (memory: faithful-later-features).** Where the ruling is silent, **today's game governs** (the OSRS
wiki's current Castle Wars page, fetched 2026-11-27, [OSW]) rather than the Dec 2004 snapshot. Our one world is a
regular world, not a dedicated Castle Wars world, so the "other worlds" column applies, except where the ruling
asks for the dedicated-world rule (the autofill portal balancing teams at the start). Unpublished numbers are
chosen and labelled **ours** in the scripts.

| rule | 2004 snapshot (sections 1, 3) | S1 builds (today) | source |
|---|---|---|---|
| Teams | portal picks the team on entry | red/blue pick a side (refused while that side is ahead); **Guthix puts you on the side with fewer players** (then the lower combat total, or mid-game the lower score), and **at the start sides more than one apart are evened by moving autofill players** | ruling; [OSW] |
| Waiting | underground caverns | **the rev 377 waiting rooms** (imported squares 36–38,148), with the countdown overlay; mid-game you join when your side has a spot; logging out there sends you to the lobby | [OSW] |
| Wait between games | UNKNOWN | **2 minutes** (other worlds; 5 on recommended worlds) | [OSW] |
| Minimum to start | 2 per side | 2 per side after balancing, else the countdown restarts | [RSW] |
| Tickets | 2 / 1 / 0 | today's other-worlds table: shut-out win 3, loser 1; win 2, loser 1; 0–0 draw 1 each; scoring draw 2 each; **15 minutes in the game** to earn any | [OSW] |
| Items allowed | UNKNOWN | potions, runes, worn and wieldable combat gear only; **no food, no coins, no capes** (the cloak replaces them); no Alchemy or enchant spells | [OSW], [RSW] |
| Bandages | UNKNOWN | heal 10% of max Hitpoints (rounded down), restore 30% run energy, cure poison; usable on teammates; no cooldown | [OSW] |
| Team kit | hooded cloak | **cloak and hood are separate worn items** (split 2 Apr 2025), can't be removed | [CLK] |
| Barricades | loc | an **NPC** (as in OSRS: NPC ids 5722–5725), 50 hp, no xp, 10 per team at once; burn (tinderbox), explode, attack; burning ones collapse and can be put out with a bucket of water | [BAR], [MAN] |
| Logout | UNKNOWN | logging in during the same game within 2 minutes puts you back in your spawn room; otherwise in the lobby with the game items removed | [OSW] |
| Leaving | items stripped | Castle Wars items are removed (a tinderbox is kept), prayers are switched off | [OSW] |

### In (order of work)
1. **Engine-free plumbing:** the arena zones in `maps/multiway.csv` (one appended block); one-line carve-outs in
   `pvp_is_attackable`/`_opt`, `death.rs2` and `login.rs2`; safe death that respawns in the team's spawn room.
2. **The controller:** Lanthus, a new NPC in the lobby (one spawn line in `m38_48.jm2`), holds the game in his varns
   and runs it on his `ai_timer`: idle → countdown → game → end. Team counts and flag holders are recomputed from the
   world on each timer, never kept as counters.
3. **Lobby:** the three portals, the bank chest (Use → bank), the scoreboards (win totals), Lanthus Talk-to and
   the ticket exchange; the Ring of Duelling's Castle Wars teleport ([R]) as the way in.
4. **Team kit and item rules** at the portals; the **score overlay** (both scores, flag states, minutes left,
   `if_settext` only when something changes).
5. **Flags:** standards `loc_add`ed on the tower roofs; take, carry (two-handed, weapon slot), drop, death drop,
   return (own flag in own castle; stepping stones), score (enemy standard at your own stand), take-from after
   3 minutes, the hint arrow on a dropped or carried enemy flag.
6. **Movement:** spawn-room energy barriers (own team only), main doors (Open/Close; Attack → broken; toolkit
   Repair), side doors (Lock/Unlock from inside, Picklock from outside: ours, a Thieving roll), every castle stair,
   ladder and spawn trapdoor, the stepping stones, the climbing rope on the battlements (one way up, expires).
7. **Supplies and siege:** the seven tables (bandages, toolkits, rocks, barricades, ropes, explosive potions,
   pickaxes), the taps and buckets, tinderboxes, barricades (NPCs), explosive potions (barricades, the catapult;
   15 damage to a dropper), the catapult (fire at X,Y up to 30,30 by two number prompts: ours until the real
   interface is imported; 5×5 splash 5–15 on everyone; burn, explode, repair).
8. **Tickets and the exchange** by the table above; red, white and gold decorative armour (steel, mithril, adamant
   stats) with today's prices, the team hoods and cloaks. Stand-in models (recoloured 274 armour) until imports.
9. **Bots:** a Castle Wars mode in `bots/crates/swarm` (section 5's bot plan, updated in the report), and the
   scripted test `castlewarstest`.

### Imported (the importer landed 2026-11-27; `docs/factions/imports/castle-wars.md`)
- The underground (waiting rooms, tunnels, rocks, cave walls) and the surface square as rev 377 has it (energy
  barriers, bandage tables in the spawn rooms), Lanthus, the barricades, the standards (on the stand and dropped,
  both locs as in 377), the hooded cloaks, every supply and reward obj. Tunnels: Mine (pickaxe), two explosive
  potions, Collapse a cave wall (pickaxe or one potion; the falling rocks kill).
### Out, or still a stand-in (second shift, 2026-11-27)
- **Interfaces, rebuilt from rev 377** (inspect-only in the importer; hand-built as our `.if`): the two team overlays
  (377 11146/11344: both scores, both flags, minutes left, the own castle's door health, side door, tunnel rocks and
  catapult), the waiting-room line (11479), the scoreboard (11333). They are CS1 on three transmitted varps laid out as
  377's varps 378/377/380, so a client (and a bot) reads the game from what 377 sent. The **ticket exchange** opens in
  the shop frame, which is what 377's exchange (11367) is. **Still a stand-in:** the catapult's aiming interface
  (11169, 164 components: it doesn't fit the 100-id range; two number prompts until a range is granted).
- **Rewards:** every reward rev 377 has: red, white and gold decorative armour (helm, platebody, platelegs,
  kiteshield, longsword) and the Castlewars hoods and cloaks. Today's later rewards (plateskirts, full helms, boots,
  magic/ranged sets, halos, the reward banners) aren't in 377: out.
- **The team cloak:** rev 377 has only the *hooded* cloak (one item, cape slot, with the hood in its model), so that is
  the team kit; today's split (2 Apr 2025: a hoodless cloak) isn't in 377. Helmets may be worn (today's rule; the 377
  hood is drawn over them). The separate Castlewars hood and cloak are 377 rewards.
- **Tickets need a free slot** ([OSW]: "Players will not receive tickets if they have no available inventory slots").
- **Climbing ropes:** built: the climbable battlements stand on bridged tiles (server level 0), so a rope used on them
  from outside the wall climbs you up (one way); no rope loc is left behind (ours).
- **Later-era extras left out:** plaudits and supply crates (dedicated worlds, 2025), the cloak's Surrender option
  (2017), the Castle Wars bracelet, the 500-total-skill barricade rule, dedicated-world barricade limits (10 + 7),
  halos, hybrid helms.
- **God-item transforms, built** ([OSW]): another god's blessed symbol, staff or holy book worn into a portal makes a
  rabbit (Saradomin's), sheep (Guthix's) or imp (Zamorak's), 377 npcs 1529-1531, with only chat, music and settings
  tabs, until the game starts. **No random events** in the arena, tunnels or waiting rooms (OSRS: "most minigames").
- The [C15] green/white minimap dots and the team-only left-click Attack need the client (section 2): out.
- **Bots:** any house's bot is sent on one game by the swarm control key `"castlewars"` (default off): it leaves its
  job, rings to the lobby, banks what may not go in, plays, banks its tickets and goes back to its job
  (`castlewars::trip_tick`). A sworn Unbanked never banks: it goes only carrying what may go in, with a free slot.
  A game with under 16 minutes left (the waiting room's minutes, less the 2 between games) earns no tickets, so the bot
  steps out and comes back for the next one (ours). The way in is the Ring of Duelling, held in the inventory: webwalk
  renders it in **6 ticks from anywhere** (Falador, Varrock, Edgeville alike; no path without a ring), and the way back
  rings to the Duel Arena and walks: lobby → Varrock 142 ticks, → Edgeville 260, → Falador 348 (webwalk ETAs).

### Exit run (2026-11-28, tw-castle-wars)
**Met on the test world:** `castlewarstest` ALL PASS (every rule case above), then an unattended 20 v 20 bot game:
autofill 20/20, the controller's own countdown, 20 minutes, **13-13 (a scoring draw), 2 tickets each to all 40**,
26 captures. Ticks over game ticks ~830-1130 on the pod: cycle 166.3 ms mean, p99 446, no tick over 600; a game
costs 2.1x an idle 40-bot crowd (+37.6 ms of player/client phases on that pod). Scaled by the NPC phase (the pod is
~6x slower than world-0), 20 v 20 projects to **roughly +3-6 ms on world-0** over the same bots at their jobs, unproven
until the world-0 ladder (docs/DECISIONS.md 2026-11-28; `docs/bench/2026-11-28-castle-wars-20v20.json`). The cap stays 20.
The world-0 ladder waits for the orchestrator's deploy.

### Team cap and performance shape
**20 per side, 40 in the game** (ours). The real rules give no cap on a regular world. Section 3's arithmetic puts
20v20 at about 7 ms worst case (every pair in view, 3× masks for combat) against the 15 ms dense-feature budget,
and 30v30 at 12–13 ms, too close to commit before measuring. One game at a time. Waiting players stand in the
lobby with one overlay and no timers of their own: an idle bot's cost. The controller does one `huntall` sweep
per timer (5 ticks while a game runs, 10 in the lobby) and sends overlay text only on change.

### Size and exit criterion
**Size: about 12 agent-days** (content 7, bots 3, tests and the full game 2), plus the import swaps.
**Exit:** `castlewarstest` passes every rule case on `tw-castle-wars` (join balance, a capture and score, flag drop
and return, respawn, barricade build and burn, a catapult shot, a door opened by each means, tickets for win, draw
and loss, a shop purchase); then a full bot game of at least 10 a side plays start to finish unattended on
`tw-castle-wars`, with the final score, the tickets paid, and a `scripts/ticks.sh 300` capture from the test
world's pod during the game. The world-0 benchmark ladder of section 5 waits for a world-0 deploy (the
orchestrator's) and is not part of this exit; tick rate is not a gate (ruling 8).


Status (2026-11-26): research spec, not built. Owner: **The Unbanked** (Oathbreaker; 0 bots, and the account doesn't
exist yet). Castle Wars won the Unbanked's Season 1 re-vote (935 votes; docs/FACTIONS.md, "Season 1 features"). It is
a minigame, so bots from every house play it. The rules that bind this spec are the frozen client (existing server
packets only), cache additions allowed, no map changes in Season 1, the real later implementation rather than a
convenience version (memory: faithful-later-features), no bot-convenience server changes, and a participant cap set
from measured tick time.

**Snapshot date.** "The real feature" means Castle Wars as of the posts from **13 Dec 2004 to 17 Jan 2005**: the
release, the 15 Dec changes, the 21 Dec changes and the 17 Jan flag rules. A rule from later than that is labelled
with its date and is used only where this spec says so. Anything the sources don't give is marked **UNKNOWN**. A
rule we invent is marked **ours**, as `teleother.rs2` does.

Sources (fetched 2026-11-26). The short names in brackets are the ones used below.
- [R] RS wiki, Update:Castle Wars (13 Dec 2004 release post): https://runescape.wiki/w/Update:Castle_Wars
- [C15] OSRS wiki, Update:Changes to Castle Wars (15 Dec 2004): https://oldschool.runescape.wiki/w/Update:Changes_to_Castle_Wars
- [C21] OSRS wiki, Update:Santa, Flax and Castlewars (21 Dec 2004): https://oldschool.runescape.wiki/w/Update:Santa,_Flax_and_Castlewars
- [RSW] RS wiki, Castle Wars (update history, including 17 Jan 2005): https://runescape.wiki/w/Castle_Wars
- [OSW] OSRS wiki, Castle Wars (modern rules plus a dated update log): https://oldschool.runescape.wiki/w/Castle_Wars
- [MAN] OSRS wiki, Castlewars manual (released 13 Dec 2004): https://oldschool.runescape.wiki/w/Castlewars_manual
- [CAT] https://oldschool.runescape.wiki/w/Catapult_(Castle_Wars) · [BAR] https://oldschool.runescape.wiki/w/Barricade ·
  [EXP] https://oldschool.runescape.wiki/w/Explosive_potion · [BAN] https://oldschool.runescape.wiki/w/Bandages ·
  [ROPE] https://oldschool.runescape.wiki/w/Climbing_rope · [CLK] https://oldschool.runescape.wiki/w/Saradomin_cloak_(Castle_Wars) ·
  [LAN] https://oldschool.runescape.wiki/w/Lanthus · [TIX] https://oldschool.runescape.wiki/w/Castle_wars_ticket ·
  [TIXH] RS wiki, Castle wars ticket (historical): https://runescape.wiki/w/Castle_wars_ticket_(historical) ·
  [DEC] https://oldschool.runescape.wiki/w/Decorative_armour · [MULTI] https://oldschool.runescape.wiki/w/Multicombat_area

---

## 1. The real feature

### Lobby, portals, teams, game length
| rule | source |
|---|---|
| The arena is south of Ardougne. It is members-only and has no other requirement. | [R] |
| Players fight for Saradomin or Zamorak, or "side with Guthix" to help keep the balance. | [R] |
| **One game lasts 20 minutes** (2,000 ticks). | [R] |
| Lanthus stands in the waiting area and briefs new players. You get the manual from him: [R] says players "buy" it, while [MAN] says you obtain it by speaking to him and gives its value as 0 until 7 Mar 2005. S1 gives it free. | [R], [LAN], [MAN] |
| The Ring of Duelling gained a Castle Wars teleport in the release update. | [R] |
| The lobby has a bank chest and the scoreboard. Red portal joins Zamorak, blue joins Saradomin, green joins Guthix. | [OSW] |
| The green (Guthix) portal puts you on the team with fewer players or the lower score. A full team refuses red or blue entry. | [OSW] (undated; the modern rule) |
| Each team waits in an **underground cavern** until the next game starts. The countdown shows near the top of the screen. | [OSW]; the countdown is from [C15] |
| The wait is "five minutes longer than the current game's remaining time". Mid-game, a spot can open when one team is short. | [OSW] (undated). The 2004 wait is **UNKNOWN**. |
| Balance: a spot opens when one team's combined combat levels are 60 lower than the other's. | [OSW] (undated; possibly later) |
| A game needs at least 2 players per side to start. | [RSW] (undated) |
| **Maximum team size: UNKNOWN.** Neither wiki gives one. | none |
| Wearing another god's items when entering a portal transforms you: a rabbit (Saradomin), a sheep (Guthix) or an imp (Zamorak). | [OSW]. [C21] fixes a bug that let players stay an "imp, sheep or bunny" outside, so the rule existed in Dec 2004. |
| Each player gets their team's cloak on entering any portal and can't wear anything else in the cape slot. "You can't remove your team colours." | [CLK] |
| The hood was part of the cloak until 2 Apr 2025. The 2004 helmet-slot rule is **UNKNOWN**. | [CLK] |
| "Attack" is the left-click option on opponents and the right-click option on teammates (15 Dec). | [C15] |
| Teammates show green and opponents white on the minimap (15 Dec). | [C15] |

### Flags and scoring
| rule | source |
|---|---|
| Each team tries to take the other's standard from its castle and carry it back to its own base. Each capture scores one point. | [R], [MAN] |
| **You don't need your own flag to score** (15 Dec 2004). | [C15]; [OSW] dates it 15 Dec 2004 |
| A yellow arrow points to the opponents' flag while it is dropped or carried (15 Dec). | [C15] |
| You can no longer carry **your own** flag away from its starting area, which closed the stair-running exploit (21 Dec). | [C21] |
| Holding your own flag inside your own castle returns it to its start point (17 Jan 2005). | [RSW] |
| You can take the flag from a teammate who has held it for more than 3 minutes (17 Jan 2005). | [RSW] |
| A taken standard reappears on its stand only when it is reclaimed or the other team scores. | [RSW] |
| A flag dropped on the stepping stones returns to its base. A flag dropped inside a castle goes back to its stand. | [OSW] (undated) |
| A flag holder can't enter their own base while carrying their own flag. Flag states: red (taken), yellow (dropped), green (safe). | [OSW] (undated) |
| What a carrier's death does to the flag (drops where they fell): **UNKNOWN** as a sourced rule; the dropped state implies it. | none |
| Which slot the standard takes, and whether its carrier can fight: **UNKNOWN**. | none |
| Win, loss or draw goes to the higher score at 20 minutes; equal scores draw. | [TIX], [TIXH] (results named) |

### Siege tools (all released 13 Dec 2004)
| item / loc | rule | source |
|---|---|---|
| Supply tables | Bandages, toolkits, rocks, barricades, rope, explosive potions and pickaxes. Moved: the bandage tables went to the spawn room on 18 Apr 2005. | [MAN]; the move is from [OSW] |
| Barricade | Set it up on your own tile. It blocks movement, has 50 hp and gives no xp when attacked. Destroy it by attacking, burning it with a tinderbox, or an explosive potion. A burning barricade can't be exploded. **"Each team can only have 10 built at any one time."** (The modern 10 inside plus 7 outside and the 500 total-skill rule are 2021–2025.) | [MAN], [BAR] |
| Tinderbox | Sets enemy catapults and barricades on fire. | [MAN] |
| Bucket and tap | A full bucket puts out a burning catapult or barricade, "but you must act quickly". | [MAN] |
| Explosive potion | Destroys barricades and catapults, and collapses the tunnel walls. Dropping one hurts the dropper only. It can't leave the arena. | [MAN], [EXP]; self-damage per [OSW]. The 2004 damage is **UNKNOWN**. |
| Bandages | Heal "some health" and some run energy, and can be used on other players. | [MAN] |
| Bandage amounts | The pre-2025 OSRS figure is 10% of Hitpoints rounded down, plus 30% run energy. The 2004 numbers are **UNKNOWN**. | [BAN] |
| Toolkit | Repairs broken doors and catapults. | [MAN] |
| Rock and pickaxe | Rocks are catapult ammunition. Pickaxes mine through the tunnels, and the manual says to collapse them behind you. | [MAN], [OSW] |
| Tunnels | Collapsible rock caves under the arena, reached by a ladder in each castle. Rocks that collapse on a player kill them. | [OSW] |
| Climbing rope | Used on the enemy battlements to climb the outer walls. Ropes vanish after a short time. | [ROPE] |
| Catapult | One per castle, on the first floor (UK), usable only by its team. Fire it at X,Y coordinates up to (30,30); shots often miss. Everyone in the 5×5 impact area takes 5–15 damage, on either team. A tinderbox or explosive potion breaks it; a toolkit repairs it. Present at release. | [CAT], [MAN] |
| Main doors | "Open" and "Attack" ops, with a broken state that a toolkit repairs. | [MAN] (toolkit); the ops are from our cache (§2) |

### Respawn, items, tickets, rewards
| rule | source |
|---|---|
| Slain players return to their team's spawn room, which the enemy can't enter. | [RSW] |
| The spawn-room doors became "Energy Barriers" so a whole team can pass at once (15 Dec). | [C15] |
| **Respawn timer (any forced wait in the spawn room): UNKNOWN.** | none |
| **Safe minigame: no items are lost on death.** | [RSW], [OSW] |
| The arena is **multi-combat**. | [MULTI] |
| Castle Wars equipment and flags can't be taken out of the game area (21 Dec). Tools and bandages vanish when the game ends or you leave. | [C21], [BAN] |
| Only potions, runes and equipable items are allowed in, and Alchemy is banned (13 Jun 2005, "shortly after"). The 2004 item rule is **UNKNOWN**. | [OSW] |
| **Tickets.** On RS before the revamp: 2 for a win, 1 for a draw, 0 for a loss. That page is undated, so it is the closest source. The modern OSRS 3/2/1-style table, the 15-minute minimum and the losers' ticket (3 Mar 2016) are later rules. | [TIXH]; the modern table is [TIX] |
| Tickets are untradeable and need an inventory slot. | [OSW] |
| Lanthus runs the ticket exchange. In Dec 2004 the rewards were decorative armour. On 21 Dec it was changed to be "equivalent to steel" and the ticket prices were raised, because the rewards were "too easy to get". Higher-tier rewards were promised for 2005. | [C21], [LAN] |
| Red decorative armour = steel stats; white = mithril, gold = adamant. Red prices: helm 4, sword 5, shield 6, body 8, legs 6. Hood and cloak 10 each. | [DEC]; prices from [OSW] and [TIXH], which agree. The pre-21-Dec prices are **UNKNOWN**. |
| The white and gold release dates are **UNKNOWN** (2005 or later). Plateskirts (2014), full helms and boots (2020), halos and magic/ranged sets (2014) are much later. | [DEC], [OSW] |
| The scoreboard tracks "which team has the most victories". | our cache examine text (§2) |

---

## 2. What already exists in rev 274

**Summary: the surface arena and the lobby are in the map and the cache. Nothing is scripted. The underground
(waiting caverns and tunnels), the standards on their stands, and every Castle Wars obj, NPC and interface are
missing. The lobby can't be reached on foot.**

### Map squares (`server/content/maps/*.jm2`)
- `maps/labels.txt:129`: `=Castle Wars/(due Dec-2004),2432,3111,0`. Our cache is the content from just before release.
- **m37_48** (x 2368–2431, y 3072–3135) holds the two castles and the battlefield, with 545 castlewars locs. Its
  terrain has 4,096 tiles on level 0, 805 on level 1, 166 on level 2 and 54 on level 3. The level-3 tiles are the two
  flag-tower roofs: 2425–2430,3073–3077 (Saradomin, south-east) and 2369–2374,3130–3134 (Zamorak, north-west).
- **m38_48** (x 2432–2495) holds the lobby, with 486 castlewars locs plus the drystone wall (x 2458–2494).
  **m38_47** holds 10 wall and battlement locs.
- **The underground is missing.** m37_148 has terrain only at y 9472–9480 (576 tiles of one floor type, locs: only
  `cavewall_top`). m38_148 (y 9472–9488) and m36_148 are the same. These are the edge of a different dungeon in
  m37_147 and m38_147. No `castlewars_blocked_tunnel_*` or `castlewars_cavewall_rockslide` loc is placed anywhere.
  The waiting caverns and tunnels ([OSW]) don't exist in our map.
- `maps/multiway.csv` (3,458 zones; read by `engine/src/engine/GameMap.ts:59`) has no arena zones.
- `git -C server/content log 432876752d..64d0d08778` touches none of m37_48, m38_48, m39_48 or m38_47, so the
  webwalk data (built at 432876752d) is current for this area.

### Locs (`pack/loc.pack:4378–4485`, configs in `scripts/_unpack/274/all.loc`)
Placed, with absolute coordinates read from the jm2 files:

| loc (all.loc line) | placed at | ops in the cache |
|---|---|---|
| `castlewars_zamorak_tele` (866), `castlewars_random_tele` "Guthix Portal" (1063), `castlewars_saradomin_tele` (849) | lobby 2436,3082 / 2436,3089 / 2436,3096, level 0 | Enter |
| `castlewars_bankchest` (1689) | lobby 2444,3083 | Use |
| `castlewars_scoreboard` ×2 (1696) | lobby 2437,3086 and 2437,3093 | View; examine "Keep track of which team has the most victories" |
| `castlewars_stair_zero_*` ×6 (1419–1461) | lobby 2435–2437,3101–3102 | none. Where they lead is UNKNOWN; the missing caverns are a guess. |
| `castlewars_saradomin_quit` (1029) / `castlewars_zamorak_quit` (1046) | level 1, 2430,3072 / 2368,3134 (inside the spawn rooms) | Leave |
| `castlewars_*_spawndoor` ×2 each (1586, 1598) | Sara level 1: 2422,3076 and 2426,3081. Zam level 1: 2377,3131 and 2373,3126 | Open. This is the **pre-15-Dec** door, not the Energy Barrier. |
| `castlewars_*_spawntrapdoor` (1610, 1618) | level 2, 2429,3074 / 2370,3133 | Open |
| `castlewars_*_maindoorl/r` (1194–1235) | Sara 2426–2427,3088. Zam 2372–2373,3119 | Open, Attack. The `_open` and `brokendoor` (Repair) variants exist (1211–1283) but aren't placed. |
| `castlewars_*_sidedoor` (1538, 1562) | 2414,3073 / 2385,3134 | Unlock (`_open`: Lock) |
| `castlewars_table_{bandages,toolbox,rocks,barricades,rope,potion,pickaxes}` ×2 each (1470–1527) | level 0, Sara 2423–2429,3073–3077. Zam 2370–2376,3129–3133 | Take-from |
| `castlewars_tap` ×2 (1683) | 2431,3077 / 2368,3130 | none |
| `castlewars_catapult_saradomin` / `_zamorak` (800 / 783) | level 1, 2413,3088 / 2384,3117 | Operate. The `_broken` variants (813, 830) have Repair. |
| `castlewars_steping_stone` ×11 (1098) | battlefield | Jump-to |
| `castlewars_battlements_*_climbable` ×22 each (1358, 1368) | castle walls | none (examine: "tie a rope to this") |
| `castlewars_topstair`, `outsidestairs_*` and `_linked`, `stair_thin_*` (1106–1165, 1665–1677) | castle stairs on levels 0–3. Thin stairs at 2399–2400,3100–3107 (the middle, down to the missing tunnels) | Climb |
| walls, battlements, banners (`castlewars_wall_saradomin` ×451, `castlebattlements` ×364, `banner_red/blue` ×53) | scenery | none |

Plain locs in m37_48 also lead to the missing underground: `ladder_cellar_directional` at 2430,3082 and 2369,3125,
and `trapdoor` at 2399,3099 and 2400,3108. The ladders between castle floors (`ladder`, `ladder_directional`,
`laddertop` at 2421,3073 / 2378,3134 / 2429,3074 / 2370,3133) are plain locs too.

Configured but **not placed**: `castlewars_saradomin_stand` / `_zamorak_stand` (765, 776: "Standard Stand", "There
should be a standard here!", op1=Return, model `loc_4377`). Only the empty stand exists; no loc config for a stand
holding its standard is in the cache. Also unplaced: `castlewars_barricade` and `_burning` (1174, 1180; no ops, so
barricades are runtime locs), `castlewars_battlements_rope_3` (1344, Climb), `castlewars_*_exit` (883, 900, the
waiting-cavern exits), `castlewars_blocked_tunnel_*` (1300–1340, Mine), `castlewars_cavewall_rockslide` (1378,
Collapse), and `castlewars_areana_stairentrance_*` (1389, 1401).

### Everything else
- **Models:** `models/game_castlewars/location/` holds 19 loc models (tables, stairs, tunnel rocks, scoreboard,
  banners; `pack/model.pack:4416–4447`) plus `loc_4377`, `loc_4421`, `loc_4422`, `loc_4435`, `loc_4436`, `loc_4444`.
  There is **no inventory or worn model** for a standard, cloak, hood, bandage, potion or ticket. The unnamed
  `models/_unpack/model_4448…4507` are not identified (UNKNOWN; render before relying on them).
- **Objs:** none. `pack/obj.pack` ends at 3893 (`wearable_stool_white`). Reusable 274 objs: `tinderbox` (590), `rope`
  (954), `rock` (968), `bucket_empty`/`bucket_water` (1925/1929), the pickaxes (1265–1275), steel
  armour for stand-in models (`steel_med_helm` 1141, `steel_platebody` 1119, `steel_platelegs` 1069,
  `steel_kiteshield` 1193, `steel_sword` 1281), and `saradomin_cape`/`zamorak_cape` (2412/2414).
- **NPCs:** no Lanthus (`pack/npc.pack` ends at 1358). For the transform rule, `imp` (708) and the sheep (42/43)
  exist, but no rabbit does.
- **Interfaces:** nothing for Castle Wars in `pack/interface.pack` (no score overlay, waiting timer, catapult or
  scoreboard). The pattern exists: `if_openoverlay` (`minigames/game_mortton/scripts/flamtaer_temple.rs2:28`,
  `area_wilderness/scripts/wilderness.rs2:2`).
- **Sound:** `pack/midi.pack:315` `castlewars` music, and `pack/synth.pack:723–730` (catapult fire, destroyed and
  repaired; exploding vial; on fire; set up barricade; put out; button).
- **Scripts:** none. The only mention is a comment, `general_use/scripts/pickables.rs2:50`.
  `general/scripts/enchanted_jewellry/ring_of_dueling.rs2:20` teleports only to the Duel Arena; the release
  post's Castle Wars option is missing.
- **Reachability (webwalk graph, `bots/target/release/webwalk route`):** the lobby is a **1,129-tile pocket**. Its
  one door (1516 at 2445,3089) opens onto a yard enclosed by the drystone wall, and there is no path from Ardougne
  (2662,3305) or Yanille (2606,3093). From the battlefield (2414,3100) the search gives up after 121,795 states.
  It reaches none of 9 probes just outside m37_48 on every side, nor Poison Waste, Tyras or Feldip, so **the arena
  is enclosed** as far as the webwalk graph can tell. Each spawn room is a closed 149-tile pocket. The castle floors
  can't be reached from the battlefield, because no door or stair has a handler.
- **Client:** `server/webclient/src` has no obj `team` field and no team-coloured minimap dots (no match for
  "team"). The [C15] green/white minimap colours and the team-dependent left-click "Attack" can't be done in the
  cache. They need a client change, so they are out of scope.
- **Engine support that exists (no engine change needed):** `LOC_ADD` (`engine/src/engine/script/ScriptOpcode.ts:260`),
  `P_TRANSMOGRIFY` (:160), `SET_PLAYER_OP` (`handlers/PlayerOps.ts:1284`), `HINT_ARROW` (`network/game/server/ServerGameProt.ts:54`),
  `SET_MULTIWAY` from `multiway.csv` (`entity/NetworkPlayer.ts:428`), `[mapzone,…]` triggers (`music/scripts/move.rs2`),
  and a death branch already used by the Duel Arena (`player/scripts/death.rs2:10–12` → `@player_death_duel`).
  PvP checks with a Duel Arena carve-out are in `skill_combat/scripts/pvp/pvp_combat.rs2:50–88`.
  The player view is 15 tiles (`network/rsbuf/build.ts:57`). The castles are about 53 tiles apart, so they can't see
  each other.

---

## 3. Season 1 subset: one playable game loop from what exists

**In scope (S1 core):**
1. **Access: the Ring of Duelling's Castle Wars teleport** ([R]), added to `ring_of_dueling.rs2` and landing in the
   lobby pocket. It is the only way in without a map change. To leave, use the ring's Duel Arena option or any
   standard teleport. The rings are a real supply job: an emerald ring plus Lvl-2 Enchant, which Season 1 scores.
2. **Lobby:** the three portals (team-full refusal; Guthix balances by players, then by score), the bank chest, the
   two scoreboards (View → a text interface with the win totals), and **Lanthus** (a new NPC with a stand-in human
   model) with Talk-to (briefing, the manual) and Trade (the ticket exchange).
3. **Waiting: the spawn rooms stand in for the missing caverns (ours, open question 2).** Between games, a portal
   puts the player in their team's spawn room (level 1, an enclosed 149-tile pocket), and its barriers stay shut
   until the game starts. The waiting countdown is an overlay ([C15]). With one game and no caverns, S1 **drops**
   [OSW]'s "wait = remaining time + 5 minutes" queue. During a game, the portal admits a player straight into the
   game only when their team has an open spot (team cap, balance). Otherwise it refuses with the time to the next
   game, so nobody waits in a room that live respawns use. The quit portals (Leave) work at any time.
4. **Team kit:** the hooded cloak, auto-equipped and not removable ([CLK]). Cape slot occupied. Hood on the head slot
   (ours: the 2004 hood rule is UNKNOWN). Other god items are refused at the portal instead of transforming the
   player until tier 1 (ours, a temporary stop). The item rule is the 13 Jun 2005 one: potions, runes and equipables
   only, no Alchemy. Castle Wars items are stripped on leaving ([C21]).
5. **The game:** 20 minutes ([R]), 5 minutes between games ([OSW] default), and a start at 2 or more per side
   ([RSW]). **One game at a time.**
6. **Flags:** the stands are `loc_add`ed on the level-3 tower roofs at game start, using new loc configs "Saradomin
   standard" and "Zamorak standard" (Take). These are runtime locs, not jm2 edits. Taking a standard swaps in the
   empty stand (Return). Scoring per [C15] (own flag not needed), the own-flag rules of [C21] and 17 Jan, take-from
   after 3 minutes, the stepping-stone and in-castle returns, and `HINT_ARROW` on the enemy flag when dropped or
   carried ([C15]). A carrier's death drops the flag (ours).
7. **Movement:** handlers for the spawn doors (as Energy Barriers: walk-through, team-only, [C15]), the main doors
   (Open; Attack → broken state; Repair with a toolkit, [MAN]), the side doors, every castle stair and ladder, the
   spawn trapdoors and the stepping stones (Jump-to). The cellar ladders, middle trapdoors and thin stairs lead to the
   missing underground, so they answer with a blocked message (ours).
8. **Combat:** the arena zones are added to `multiway.csv` ([MULTI]; this is zone config, not terrain; see open
   question 1). A `[mapzone]` trigger sets `set_player_op("Attack", 2)` while the player is in the arena, the way
   the Wilderness does. That op labels every visible player, so **attacks are limited to opponents by the team
   check** in a Castle Wars carve-out of `pvp_is_attackable` and `_opt` (teammate → "refused", no Wilderness level
   check). The [C15] left-click-on-opponents rule needs the client (§2), so it is out of scope. A death branch keeps
   everything, respawns the player in the team spawn room, and drops the flag.
   **Containment (ours):** leaving the arena zones by any route except a quit portal or the game's end returns a
   carried flag, strips the Castle Wars items ([C21]), and sends the player to the lobby. A non-participant who
   enters the arena zones is sent to the lobby. The arena tested as enclosed (§2), so this is only a guard.
9. **Supplies:** the bandage and toolkit tables (Take-from). There is no food, so bandages are the healing.
10. **Score overlay:** team scores, the three flag states (safe/taken/dropped, [OSW] colours as text) and the time
    left, by `if_settext`. That is what players see, so it is also how bots read the game.
11. **Tickets and rewards:** 2 for a win, 1 for a draw, 0 for a loss ([TIXH], the closest source), given to those
    present at the end (ours). The exchange sells red decorative armour (steel stats; helm 4, sword 5, kiteshield
    6, platebody 8, platelegs 6; [C21], [DEC]) and the team hood and cloak (10 each). Stand-in models: steel armour
    recoloured red.

**Deliberately left out of S1:** barricades, tinderboxes, buckets and taps, explosive potions, the catapult and its
rocks, climbing ropes, the god-item transforms (tier 1–2), white and gold armour (tier 3), the underground waiting
caverns, tunnels, pickaxes and rockslides (Season 2: map work), and the green/white minimap colours plus
left-click Attack on opponents ([C15]; the 274 client has no team field, §2, so the frozen client rules them out). Later-era rules stay out: plaudits, dedicated worlds, the 500-skill
barricade rule, the 15-minute ticket minimum and the losers' ticket.

**Participant cap: 20 per side (40), provisional, to be confirmed by the benchmark in §5.** The arithmetic:
- Budget: the charter's dense-feature rule says a full war adds no more than **15 ms** to the mean. World-0 is
  138.9 ms mean at 498 players (`docs/bench/2026-11-26-baseline.json`, p99 252.6 ms), so a game lands at about
  154 ms, well under the 300 ms ceiling. Content never spends the recruiting headroom.
- Participants are existing bots that leave their jobs for a game, so their base cost (~0.28 ms per player-tick,
  138.9/498) moves with them and is roughly neutral. What's new is **density times activity**.
- Density: the clustered-idle bench (`docs/bench/2026-11-14-tick.md`) shows 100 bots all in view cost 9.1 ms of
  `client_out`, about **0.9 µs per in-view pair**. In practice it was nearly linear to N=1000, because view caps
  limit pairs, so N² is the worst case here. Combat adds masks: hitsplats, anims, face-entity. Assume 3× per pair
  (**unmeasured**). Worst case, everyone in one view: 40 × 39 pairs × 2.7 µs ≈ **4.2 ms**. The castles are 53 tiles
  apart against a 15-tile view, so the real pairs are fewer.
- Pathing: fighters chase and re-click. Today's server BFS is ~26 ms over 498 players (~52 µs per player-tick on
  average). If fighters cost twice the average, the extra is 40 × 52 µs ≈ **2.1 ms**.
- Scripts (flag, overlay and door timers, about 40 `if_settext` per change) cost under 1 ms.
- **Estimate at 20v20: about 7 ms**, with room for the 3× assumption to be off by 2×. At 30v30 the worst case grows
  to ~12–13 ms, which is too close to 15 ms to commit to before measuring. The cap becomes the largest step on the
  benchmark ladder that holds the budget.

---

## 4. Earned expansions

The gates are counted host-side. Each finished game writes one `session_log` line per participant through the
logger (DB table `session_log`, `server/engine/prisma/multiworld/schema.prisma:103`; the death script already logs
this way, `death.rs2:26`): `castlewars: game G end sara S zam Z team T result W tickets K flags F`. It also bumps
perm varps (games, flags captured, tickets earned) in the player save (`data/players/<profile>/<user>.sav`,
`LoginServer.ts:134`). Slice C's `accomplish.py` reads the DB lines with `scripts/db.sh -e`. Nothing is transmitted
to clients that a player wouldn't see. Recruit grants come from the reward ledger (Slice C) and are priced from
measured headroom (about 0.28 ms each at today's cost). The numbers here are placeholders for that ledger.

| tier | adds (all from the cache, no map change) | gate (world totals) | Unbanked reward |
|---|---|---|---|
| **T0 = S1 core** | §3 | ships | Oathbreaker's account is created when the first full game (≥5 per side at the start) finishes. He is their banker, and in Castle Wars no one needs a bank. |
| **T1 Siegecraft** | Barricades (runtime locs, 50 hp, **10 per team** at a time, [MAN]), tinderbox, bucket + taps, explosive potions (barricades only until T2), and the god-item transforms (imp, sheep; rabbit stand-in) | 25 finished games at ≥5 v 5 | first recruits (e.g. 5) |
| **T2 Engines** | The catapult (an X,Y interface up to 30,30, 5×5 splash 5–15 on both teams, burn/explode/repair, [CAT]), rocks, climbing ropes on the battlements ([ROPE]), and explosive potions on catapults. The catapult costs most per use, so re-measure before shipping. | 100 flags captured | recruits (e.g. 10) |
| **T3 Exchange** | White (mithril) and gold (adamant) decorative tiers at Lanthus, priced as on [DEC]/[OSW] (40–80 and 400–800). Their 2005 release dates are UNKNOWN. | 2,000 tickets earned | recruits (e.g. 15); an Unbanked outfit (LORE "Outfits": it is earned in game and never needs a bank) |
| **Season 2** | Map work: the underground waiting caverns (replacing the S1 stand-in), the tunnels, pickaxes, rockslides (instant kill under collapse), and the cellar, trapdoor and middle-stair links. Possibly a walking path to the lobby. Regenerate webwalk afterwards. | Season 2 | n/a |

The tiers fit the Unbanked creed. Castle Wars is the one place their bots can fight without losing what they carry:
a safe death keeps all items ([RSW]), tickets sit in the inventory (stackable: ours, unsourced), and the armour is worn.

---

## 5. Build plan

**Content (`server/content`, branch `rsarmy`, via the `engine-change` skill; new directory
`scripts/minigames/game_castlewars/`):**
- `configs/castlewars.obj`: standards ×2, hooded cloaks ×2 (cape and head), bandages, toolkit, ticket (stackable: ours, unsourced;
  untradeable), manual, red decorative helm/platebody/platelegs/kiteshield/sword, and team hoods and cloaks for the
  shop. All use stand-in models recoloured from existing 274 models. The standards' slot and two-handedness are
  UNKNOWN, so we choose weapon slot, two-handed (ours).
- `configs/castlewars.loc`: the two "standard" locs (Take) that show the stand holding its flag, and the barricade
  ops for T1. Ops for the existing locs go into handler scripts. Their configs stay as they are.
- `configs/castlewars.npc` (Lanthus), `castlewars.inv` (ticket exchange stock), `castlewars.varp` (team, the game
  counters as perm, carry timer), and `castlewars.constant` (the arena zones, the stand and spawn squares, 2,000-tick
  game, 500-tick wait, team cap 20).
- `interfaces/`: `castlewars_overlay.if` (scores, flag states, time), `castlewars_wait.if` (countdown) and
  `castlewars_scoreboard.if`. The catapult interface comes in T2.
- `scripts/`: `castlewars_game.rs2` (one controller on a world timer: lobby → wait → game → end, tickets, stand
  `loc_add`/`loc_del`), `castlewars_portals.rs2`, `castlewars_flags.rs2`, `castlewars_doors.rs2` (doors, stairs,
  ladders, stepping stones, blocked underground links), `castlewars_tables.rs2`, `castlewars_combat.rs2` (a mapzone
  op set and the attack checks), and `lanthus.rs2`.
- Edits: `ring_of_dueling.rs2` (the Castle Wars option), `player/scripts/death.rs2:10` (a branch like the duel one),
  `skill_combat/scripts/pvp/pvp_combat.rs2:50,69` (carve-outs), `maps/multiway.csv` (the arena zones; open question
  1), and the `music.dbrow` region mapping for `castlewars`.
- **No engine change.** Every primitive exists (§2). The engine's tick metrics (TickRing) already report the bench.

**Bots (`bots/crates/swarm`, one runtime: a new `Job::CastleWars` in rcarmy; memory: one-system-not-parallel):**
- `net.rs`: an `op_player(n, pid)` wrapper over the existing `OPPLAYER1–5` (`rs-proto/src/prot.rs:112–144`).
- Travel: rub the ring (a webwalk transport), then walk inside the arena once the door and stair handlers exist
  (`scripts/gen-webwalk.sh`, the `webwalk` skill).
- State the way a player sees it: the overlay text (`IF_SETTEXT`), the hint arrow, stand loc adds and removes from
  zone updates, the team from the worn cloak, and chat messages. No transmitted varps.
- Roles per side: runners (Take, carry, score; Return own flag), defenders (hold the stand room and fight
  carriers), and medics (bandage tables, bandages used on teammates). Fighting reuses `duel.rs` (styles, weapon
  ladder) and the `farm.rs` prayer flick (`shift_flick`). Check the PvP protect-prayer rule in
  `pvp_melee.rs2` before relying on it. Deaths are free and expected (memory: deaths-ok-progression-first).
- Draft: a game pulls up to 20 per side from combat-capable jobs. The Steels and Charter fighters come first, then
  Unbanked recruits once they exist. Bots come back to their jobs when the game ends.
  `kubectl get bots` shows `job=castlewars`.

**Exit criterion (Season 1 core):** run the benchmark ladder **10v10 → 20v20 → 30v30**, one full 20-minute game per
step, with `scripts/ticks.sh 300` taken over the game's middle 300 ticks. The cap is the largest step where
**world-0's mean is ≤ 15 ms above the same-hour baseline (≤ ~154 ms against 138.9) and p99 < 600 ms**. Then one full
game at that cap must finish with at least one capture scored and tickets paid. Its tick numbers go into
docs/DECISIONS.md.

**Size:** content ~5–6 agent-days (controller, flags, doors and stairs, death and PvP, interfaces, objs, NPC and
shop). Bots ~3 days (job, roles, state reading, webwalk regeneration). Bench and tuning ~1 day. **About 10 agent-days
for S1 core.** T1 is about 2 days, T2 about 3 (the catapult interface), T3 about 0.5.

---

## 6. Open questions for the user

1. **Do runtime locs and zone config count as "no map changes"?** S1 places the standards with `loc_add` at game
   start (they are configured but never placed in 274) and adds the arena to `multiway.csv` (Castle Wars was
   multi-combat). Neither edits a `.jm2`. Recommendation: yes to both.
2. **Waiting room stand-in.** The real underground waiting caverns aren't in our map. S1 uses each team's
   spawn room (an enclosed level-1 room) as its waiting room until Season 2 builds the caverns.
   It also drops the "remaining time + 5 minutes" queue: between games you wait in the spawn room, and mid-game you
   join only when a spot is open. Is that acceptable, or should players wait in the lobby until the game starts?
3. **Who plays before the Unbanked have bots?** S1 drafts up to 40 fighters, mostly Steels and Charter fighters,
   away from their volume jobs for 25 minutes per game, and the world's results earn the Unbanked their first
   recruits. Is drafting other houses' bots to earn the Unbanked's recruits what you want, or should those games
   also score for the house each player came from?
