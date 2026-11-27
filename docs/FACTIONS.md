# Factions

Status (2026-11-26): **slice A is live.** The Faction CRD, five factions, and every Bot labelled `rsarmy.dev/faction`
(`bots/tools/factions.py sync`). The full proposal (theming, the reward economy, the performance contract and the
population ladder) is `docs/factions/charter.html`, published as an artifact for review. This doc keeps the decisions
and the parts that are being built.

## Decisions so far (user, 2026-11-26)
- **One world.** No realm worlds: new content and new bots run on world-0.
- **The client API is frozen.** Only existing server packets. Cache additions (objs, locs, NPCs, interfaces, maps,
  varps) are fine because the webclient downloads the cache from the engine.
- **The tick stays flat.** A new job costs no more per bot-tick than the job it replaces. Recruits only come out of
  measured headroom under a 300 ms mean tick.
- **Many more bots, earned.** Factions are rewarded with recruits, treasury grants, petitions and site claims for
  accomplishments that can be verified from game state. Bot count is not raised by hand.
- **The Unbanked** are a real faction. Its members never bank or note, and drop whatever they carry when they die.
  Its one representative, **Oathbreaker**, may bank and note. His clanmates trade him their loot and he banks it for
  them, so he is the clan's bank. He is also the only Unbanked who trades with the other factions.
  **It is an oath, not a rule (user, 2026-11-27).** Nothing enforces it: no bank refuses anyone. A sworn member who
  opens a bank is shunned and joins another faction (`swarm::oath`: its `rsarmy.dev/faction` and `rsarmy.dev/oath`
  labels are dropped, the annotation `rsarmy.dev/shunned` keeps when and where, and `factions.py sync` labels it by
  its group). The founding band is 13: Oathbreaker and twelve sworn (`infra/k8s/army/unbanked-bots.yaml`), a headcount
  that matches no other house.
- **Houses are in the Wilderness.** Each leader controls their faction's house. The Wilderness gets a set of
  improvements to make that worth it (below).

## Season 1: the existing map (user, 2026-11-26)
"The first season of lore will be just on the existing map without any augments. We should ensure the factions are
incentivised to do their content in droves. Always able to provide resources for all who need."
- **No map changes in Season 1.** The Wilderness houses, waystones, richer ground, shrines and the neutral square
  are **Season 2+**. In Season 1 the houses exist in the story and in the leaders' speeches. Each faction works from
  the seat it already has (Edgeville, Falador west, Seers'/Draynor, the Steels' sites).
- **Tele Other** is a new spell, not a map change, so it stays in Season 1. The user asked for it on 2026-11-26.
- **Rewards in Season 1 score volume and supply:**
  - *volume:* existing content done in droves, meaning xp, quests completed, and goods gathered and made;
  - *supply:* no one went without, meaning desk stock never empty, kits delivered, food needs met, and requests
    filled between houses.

  A house that hoards scores less than one that supplies. Slice C's `accomplish.py` counts these first.

## Season 1 features: chosen by re-vote (2026-11-26)
The user **voided the first vote**: "We should redo the voting but make the features actual runescape features we
would add. slayer and I guess rune pouches would count but other things are more ambiguous. Deposit boxes are not a
feature we should be looking for." Later: "castle wars sounds fun... the place exists it is just not implemented (may
be lower lift to build)."

A second vote of all 490 accounts is running (the lore-council session's `election.py`; poll at the spectate board
`#t-the-vote-2`). Every candidate is a real later RS2 feature, with its release date checked on the OSRS wiki and its
absence from rev 274 confirmed. These are the `covets` in `infra/k8s/army/factions.yaml`:

| house | candidates |
|---|---|
| Ninth Altar | the Abyss + essence pouches (Jun 2005), Astral altar / Lunar Diplomacy (Jul 2006), Death altar / Mourning's End II (Oct 2005) |
| Falador Charter | Grand Exchange (2007), Construction (May 2006), Clan Chat (Aug 2007) |
| Greenwardens | Farming (Jul 2005), Hunter (Nov 2006), Fairy rings (Jul 2006) |
| Iron Oath | Slayer (Jan 2005), Barrows (May 2005), TzHaar Fight Cave (Oct 2005) |
| Unbanked | Bounty Hunter (Dec 2007), Clan Wars (Dec 2007), Castle Wars (Dec 2004; its arena locs are already in our cache) |

**Winners (re-vote closed 2026-11-26: 490 of 490 ballots; data `bots/data/elections/season1-v2/` on
`worktree-lore-council`).** Each house's own members agreed with the world.

| house | Season 1 feature | score | runners-up | RS2 release |
|---|---|---|---|---|
| Falador Charter | **Blast Furnace**, the user's pick after striking the Grand Exchange ("it rewards having coins a bit too much"). Keldagrim isn't in rev 274, so the user's ruling is "a little fibbing": it sits in the **Dwarven Mine beneath Falador** for now, with faithful mechanics | | Construction, Clan Chat | Aug 2005 |
| Greenwardens | **Farming** | 1596 | Fairy rings 1447, Hunter 1096 | Jul 2005 |
| Iron Oath | **Slayer** | 1101 | Barrows 884, TzHaar Fight Cave 793 | Jan 2005 |
| Ninth Altar | **the Abyss + essence pouches** | 1528 | Death altar 1133, Astral altar 1041 | Jun 2005 |
| Unbanked | **Castle Wars** | 935 | Clan Wars 652, Bounty Hunter 144 | Dec 2004 (the arena locs are already in our cache) |

Each one is built to its real later implementation (memory: faithful-later-features): research and cite the
mechanics first, then build, and the owning house's bots automate it.
**Scope rule (user, 2026-11-26): "We need to focus on what currently exists and what subset of that we should build.
If an agent wants more content they will have to earn it."** Each feature ships first as the subset buildable from
what rev 274 already has (cache, map, NPCs, objs). The rest is cut into tiers, each gated by an accomplishment the
house must reach. The research specs are `docs/factions/features/<feature>.md`. They are not equal in size. Farming (a new
skill, growth timers, patches across the map) is the big one. Castle Wars has its map already. Slayer and the Abyss are mid-sized. Plan the parallel work with that in mind.

## Rulings on the specs (user, 2026-11-27)
1. Features may pull in what rev 274 lacks: NPCs, locs, map squares and models **imported from a later cache**, at
   the feature's real site. The Blast Furnace's fibbed site, under Falador, stands.
2. **Slayer:** based mostly on what we have, **plus Wilderness Slayer**. **Farming:** copy today's game with as
   little change as possible. **The Abyss:** build it in Season 1 (import it).
3. New skills (Slayer, Farming) **count toward the total level**.
4. **The Mage of Zamorak's rune shop opens.**
5. **The Unbanked train.** Oathbreaker gets them armour and weapons by trading with the other houses.
6. **Castle Wars** mostly ignores factions: the autofill (Guthix) portal balances teams at the start, and every bot
   plays to maximise its points.
7. **Tolls:** "each feature needs to have a cost reasonable for the house to deliver, with the majority of the cost
   being from the house that will benefit. Think of it like we are constructing the feature, also roleplay that as
   well." See docs/factions/WORKS.md.

8. (2026-11-27, to the orchestrator) **The Blast Furnace is worked by players** together (pedals, pump, stove, belt):
   "it should be collaborative". **Farming seeds the older way:** drops and Master Farmers, no seed shop. **The Mage
   of Zamorak sells only runes that existing shops already sell**; no new access to laws or natures. **Tick rate is
   not a gate yet:** "focus on building the 5 features". **Lore posts during development:** the Architect posts in
   each work's thread as the build moves; deploys need no other sign-off.

9. (2026-11-27) **Wilderness Slayer gets Larran's keys**: "even if it is just the key drops for now (we can add the
   chest later)". Keys drop on Krystilia's tasks by the real rule; the chests are not built yet.
   **Slayer also gets the 30-point task skip and the reward shop** ("add the 30 point skip and the reward shop too"),
   stocked with the real rewards that can exist in our game. Blocking tasks was not asked for.

## Resources
- `Faction` (rsarmy.dev/v1): `infra/k8s/base/faction-crd.yaml`. Objects in `infra/k8s/army/factions.yaml`
  (hand-written: title, creed, motto, seat, colour, leader, groups, covets, house, bankers, backstory).
- Membership is the label `rsarmy.dev/faction` on each Bot. `factions.py sync` labels unaffiliated Bots from
  `spec.groups` and writes status (members, online, byJob). `bots-import.py` labels new Bots. A manual
  `kubectl label --overwrite` moves a bot for good.
- `kubectl --context rsarmy -n rsarmy get factions` (and `-o wide` for leader and house), `get bots -o wide` shows
  the faction.

## The leaders
| faction | leader | house (Wilderness) | groups | members at 2026-11-26 |
|---|---|---|---|---|
| The Ninth Altar | Runelord | The Ninth Sanctum, ruined chaos chapel (~lvl 12) | rc | 124 |
| The Falador Charter | Ada Smith | The Ditch Exchange, just past the ditch (~lvl 2) | fleet, supply | 239 |
| The Greenwardens | Lux Carter | The Ashgrove, the dead woods (~lvl 15) | wood | 105 |
| The Iron Oath | Ned Steel (strongest; Ada Steel founded it) | The Oathkeep, the reclaimed dark fortress (~lvl 14) | steels | 22 |
| The Unbanked | Oathbreaker | Rogues' Hold, the rogues' castle (~lvl 52) | fleet (by label, not group) | 13 (founding band) |

The house sites are planned and still need to be confirmed on the map. The backstories live in each Faction's
`spec.backstory`.

- **Runelord.** A Wizards' Tower apprentice, failed for asking where essence comes from. The maps show eight
  altars; he swears a ninth lies sealed under the Wilderness, and every rune the Altar crafts is one more step of the dig.
- **Ada Smith.** A Falador bank clerk who noticed the vault only balanced on the days she worked. She left with the
  ledger and wrote the Charter on its back pages. The Ditch Exchange is the only neutral floor in the north.
- **Lux Carter.** The last hand-cutting fletcher in Seers' when the guild sold the yews. He walked north and found
  the Wilderness forests dead but not gone; every log cut in the south pays for a sapling in the north.
- **Ned Steel** leads the Oath because he is its strongest sworn, by the Oath's own law (user, 2026-11-26).
  **Ada Steel**, the founder, swore the first Oath on a cold anvil in Edgeville: never retreat, never leave a sworn behind. She
  learned to flick prayers by losing, one tick at a time. One name on the Oathkeep's wall is struck through.
- **Oathbreaker.** The second to swear the Oath and the first to break it. He left a sworn behind to carry out a
  chest no one else could lift. Now he holds the Unbanked's only bank key, notes their plunder, and trades for them
  at the Ditch Exchange with his hood up.

## Leaders control their houses (planned, content)
Faction membership becomes a game fact, not only a kube label, so it works for human players as well:
- **Swearing in.** The house steward sets `%faction` (1–5) by dialogue, and the leader holds `%faction_rank`. The kube
  label says which faction a bot *should* join; the bot swears in through the steward like a player would.
- **Leader powers, through the house's dialogues:** open or close the house door to guests, set the tithe the house
  chest takes, raise a banner, and name a champion.
- **House chest.** A members-only deposit chest. The Unbanked's chest answers only to Oathbreaker.
- **The Unbanked oath in game.** ~~Banks and note-exchange NPCs refuse `%faction=unbanked`~~: struck by the user
  (2026-11-27). The oath is kept, not enforced. A sworn member who banks is shunned (see the top of this page).
  Unbanked members may trade Oathbreaker, and no one outside the clan. He banks what they hand him and gives it back on
  request. The bots follow the bank-to-bank pattern, with Oathbreaker standing in for the bank.

## Wilderness improvements (planned)
Each one is content only, within the frozen client, and has to follow the performance contract: personal state,
sparse sites, timers instead of clicks.
1. **The five houses** as new locs on Wilderness map squares (map edits; regenerate webwalk afterwards).
2. **Waystones** linking the houses and Edgeville, as teleport locs. They cut walking, so they lower the tick.
3. **Richer ground:** more rocks, trees and fishing spots in the deep Wilderness, with yields worth the risk.
4. **Contested shrines:** capture points that score accomplishments for the holding faction. They become the base
   for faction war.
5. **A neutral floor at the Ditch Exchange:** a small non-PvP square (a carve-out in `~wilderness_level`), so
   Oathbreaker can trade there.

## Build order
- [x] Slice A: Faction CRD, five factions, labels, bots-import, status sync.
- [ ] Slice B: **Tele Other** (the first expansion; user, 2026-11-26: it replaces teleport tablets, which were deleted).
  It follows the later game's rules (memory: faithful-later-features). Sources: the 14 March 2005 update "Magic and
  Wilderness Updates" and the OSRS/RS wiki Teleother pages, cited in `teleother.rs2`.
  - Tele Other Lumbridge, Falador and Camelot: Magic 74/82/90, members, soul and law runes, 84/92/100 xp.
  - The target must have **Accept Aid** on. It's a new On/Off pair in the options tab, high and low detail (bots log
    in low-detail, so their tab is `options_ld`), and off by default. While it's off the target gets no offer.
  - The target's window says who cast it and where it goes, with Accept or Decline. **Runes and xp are used even when
    declined.** Casting speed is 10 ticks. The target's teleport passes the same checks as their own (`~teleport_gate`).
  - Not in the sources, so ours: the caster's message when Accept Aid is off, the caster's Wilderness rule, and the
    landing squares (we use the standard teleports' squares). The spell anims are stand-ins from the 274 cache.
  - **Local test passes** for all three spells and all three cases (`teleothertest --spell ...`): Accept Aid off
    means no offer and runes kept; declined means runes used and the target stays; accepted means the target lands.
  - Not deployed yet; that needs a world restart. Bot use: a target bot must turn Accept Aid on and meet the caster.
    It lands only in Lumbridge, Falador or Camelot and walks on from there. It's a meet-up service between houses,
    not a teleport to anywhere. The baseline is `docs/bench/2026-11-26-baseline.json`.
- [ ] Slice C: `accomplish.py` (what the DB actually holds first), and the reward ledger.
- [ ] Slice D: swearing in, and a first house (the Ditch Exchange).
  - [x] The Unbanked's founding band (2026-11-27): Oathbreaker and 12 sworn, Thieves at the Lumbridge marks. The sworn
    drop what isn't coin and keep their coins (they lose them when they fall). No Unbanked member uses the Charter's
    treasury or is re-jobbed or rebalanced by the fleet. Bank use by a sworn member gets it shunned (`swarm::oath`).
  - [ ] Oathbreaker's clan bank: clanmates trade him their loot, and he banks it and hands it back on request. Until
    then the sworn keep their own coins, and he banks his own junk.
- [ ] Slice E: waystones and richer ground.
