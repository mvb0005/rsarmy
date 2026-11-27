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
- **Houses are in the Wilderness.** Each leader controls their faction's house. The Wilderness gets a set of
  improvements to make that worth it (below).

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
| The Iron Oath | Ada Steel | The Oathkeep, the reclaimed dark fortress (~lvl 14) | steels | 22 |
| The Unbanked | Oathbreaker | Rogues' Hold, the rogues' castle (~lvl 52) | none yet | 0 |

The house sites are planned and still need to be confirmed on the map. The backstories live in each Faction's
`spec.backstory`.

- **Runelord.** A Wizards' Tower apprentice, failed for asking where essence comes from. The maps show eight
  altars; he swears a ninth lies sealed under the Wilderness, and every rune the Altar crafts is one more step of the dig.
- **Ada Smith.** A Falador bank clerk who noticed the vault only balanced on the days she worked. She left with the
  ledger and wrote the Charter on its back pages. The Ditch Exchange is the only neutral floor in the north.
- **Lux Carter.** The last hand-cutting fletcher in Seers' when the guild sold the yews. He walked north and found
  the Wilderness forests dead but not gone; every log cut in the south pays for a sapling in the north.
- **Ada Steel.** Swore the first Oath on a cold anvil in Edgeville: never retreat, never leave a sworn behind. She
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
- **The Unbanked rule in game.** Banks and note-exchange NPCs refuse `%faction=unbanked` unless the player holds the
  banker rank, and Oathbreaker is the only one who does. Unbanked members may trade Oathbreaker, and no one outside the
  clan. He banks what they hand him and gives it back on request. The bots follow the bank-to-bank pattern, with
  Oathbreaker standing in for the bank.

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
- [ ] Slice B: teleport tablets (the first expansion). Break op on a stackable tablet obj, made by using a law rune
  on soft clay. No charter quest in v1. Webwalk transport edges so the bots use them. Measured against
  `docs/bench/2026-11-26-pre-tablets.json` (498 players, 138.9 ms mean, 252.6 ms p99).
- [ ] Slice C: `accomplish.py` (what the DB actually holds first), and the reward ledger.
- [ ] Slice D: swearing in, a first house (the Ditch Exchange) and the Unbanked bank rule. Create the Oathbreaker account.
- [ ] Slice E: waystones and richer ground.
