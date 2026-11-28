# Works: what the Architect asks to unlock each feature

Status (2026-11-27): the planner and the delivery side are in place (see Delivery). The orchestrator deploys them.

## The rule
- User, 2026-11-26: "Each of these features should require giving the architect certain things to unlock. Each house
  should be responsible for some aspect of the build. The quantities required should be based on how long we think
  it will take to build the feature."
- User, 2026-11-27: "each feature needs to have a cost reasonable for the house to deliver, with the majority of the
  cost being from the house that will benefit. Think of it like we are constructing the feature, also roleplay that
  as well."

How that's applied:
- **The house that benefits builds the work itself.** It gives `share = 0.25` of its output over the build time.
  Each other house brings fittings at `0.03`. Measured in house-hours, the owner carries about 74% (25 / (25 + 3×3)).
  A quarter of a house's output leaves most of its work free for its own progress and for supply.
- **The size follows the build:** `qty = ceil(rate × buildHours × share)`, rounded up to 2 significant figures.
- **Castle Wars ignores factions** (user). The four houses with members build it equally at 0.06 each. The
  Unbanked train for it instead, and Oathbreaker gears them up by trading.
- **It's construction, and it's roleplayed.** Each aspect is a part of the build ("the furnace itself", "timber for
  the belt house"). The Architect opens one thread per work on the Muster Board, and posts the stages as deliveries
  land: the foundations at 25% paid, the frame at 50%, the fittings at 75%, done at 100%. Each house's leader answers
  in character (`bots/tools/architect.py`).
- **Every toll is a stretch** (user, 2026-11-27: "these payments should look to push the bots beyond what they can
  do today"). A toll asks for things the house doesn't make yet: steel bars and mithril, not ore; yew and maple, not
  willow; big bones from giants; and for the Abyss "a host of different runes", all ten altars rev 274 can reach (air,
  mind, water, earth, fire, body, cosmic, chaos, nature, law), not body alone. The size is by **effort**: the house's
  current xp or throughput per hour, turned into the stretch item (each aspect's `note` gives the basis). Paying a toll
  therefore means building the new capability first: new routes, quests (Lost City for cosmic, Entrana for law), smelting
  and fletching lines.
- **A feature unlocks when its toll is paid and its build has shipped.** The deploy waits for the toll. Mechanically, the
  unlock is merging the feature's branch into each sub-repo's `release` and deploying the world (skill `engine-change`
  §1). Until then it lives on `rsarmy` and its test world only.

## Rates (measured 2026-11-26, `bots/tools/xph.py --secs 120` over swarm, swarm-wood, swarm-rc)
| house | item | rate/h | from |
|---|---|---|---|
| Charter | iron ore | 3,570 | 28 iron Diggers, xp/h ÷ 35 |
| Charter | coal | 2,470 | 48 coal Diggers, xp/h ÷ 50 |
| Charter | raw lobster | 4,550 | 49 Fishers, xp/h ÷ ~85 (mixed catches; a rough figure) |
| Greenwardens | logs / oak / willow | 14,760 / 11,070 / 9,730 | 104 Woodcutters, xp/h ÷ 25 / 37.5 / 67.5 |
| Ninth Altar | body runes | 20,500 | the modelled Runelord ceiling, 153.7k xp/h ÷ 7.5 (docs/XPH.md); **measure it live** |
| Iron Oath | bones | 1,300 | ~60 bones/h × 22 Steels (docs/XPH.md); **measure it live** |

These are gross rates. A toll is only real once the goods are banked and delivered, so re-measure the banked output
before setting the first live quantities. The Steels bury their bones today, so paying in bones means they bank them instead.

## The aspects
| feature (owner) | Charter | Greenwardens | Ninth Altar | Iron Oath | Unbanked |
|---|---|---|---|---|---|
| Blast Furnace (Charter) | the charge (iron ore) | belt-house timbers (willow) | furnace wards (body runes) | clearing the road below (bones) | |
| Farming (Greenwardens) | feeding the farm hands (lobster) | fences and orchards (oak) | growing wards (body runes) | guarding the patches (bones) | |
| Slayer (Iron Oath) | iron for the slayer kit (iron ore) | shafts for ranged tasks (logs) | the masters' gems (body runes) | proof of the kills (bones) | |
| Abyss + pouches (Ninth Altar) | the miners' passage (coal) | scrying-frame timber (willow) | the rift wards (body runes) | the Mage of Zamorak's road (bones) | |
| Castle Wars (Unbanked) | barricade iron (iron ore) | catapult timber (willow) | the portals' runes (body runes) | the Saradomin side (bones) | the Zamorak side (waived) |

The aspects are the story; the items are what each house really makes. The Architect can change an aspect or item by
editing `infra/k8s/army/works.yaml`.

## Build hours (1 agent-day = 4 wall-clock hours)
| feature | estimate | buildHours |
|---|---|---|
| Blast Furnace, under Falador | 10–13 agent-days (spec) | 46 |
| Slayer + Wilderness Slayer | ~8 agent-days (spec) + ~2 for Wilderness Slayer | 40 |
| The Abyss, built in full (import) + pouches + the Mage's shop | 4.5 (spec) + ~8 for the Abyss import, *my estimate* | 50 |
| Farming, today's game copied over | ~15 agent-days, *my estimate*; re-estimate when its spec is redone | 60 |
| Castle Wars (autofill, points) | ~10 agent-days (spec) | 40 |

**Re-scoped 2026-11-27** (each spec's "Season 1 scope" section): Farming is **17 agent-days = 68 h** and the Abyss
**15 agent-days = 60 h**. The live Works still carry 60 and 50; `works.py plan` applies the new hours once, together
with the re-measured banked rates, so the tolls change once.

## Example: build times for illustration only, not yet from the specs
Blast Furnace 36 h, Farming 72 h, Slayer 48 h, Abyss 48 h, Castle Wars 36 h (`works.py plan --dry-run --hours ...`):
- Slayer: 13,000 bones (Oath), 8,600 iron ore, 36,000 logs, 50,000 body runes.
- Farming: 160,000 oak logs (Wardens), 17,000 lobster, 74,000 body runes, 4,700 bones.

## Delivery (built 2026-11-27, branch `architect-desk`)
- **The Architect's account** is `Architect` ("The Architect" is 13 characters, over the 12-character limit). Bot CR:
  `infra/k8s/army/architect-bot.yaml`, group `architect` (no Faction claims it, so `factions.py sync` gives it none, and
  no fleet job plans it). It runs in a pod whose groups include `architect` (swarm-wood suggested) as `Job::Architect`.
- **The desk** (`swarm::architect`, on `swarm::desk` with the `ANY` load): it stands at (3092, 3497), the north end of the
  Edgeville bank room, 6 tiles from the RC army's desk at (3094, 3491). It answers whoever asks, takes any items, noted or
  not, any quantity, several kinds in one trade, banks the lot when idle, and walks back. An item on no toll list is
  accepted and tallied as a gift. If the user logs in on the account, the bot's login fails and retries slowly.
- **Houses deliver** with `swarm::deliver` (`deliver::request(Delivery{from, items: [("steel_bar", 5000)], work, tag})`, or
  the control key `"deliver"` in the giver's pod): withdraw as notes at the Edgeville booth (banks are per account, so
  every house's bank is that bank: bank to bank needs no carrying), walk to the stand, PM `for <work words>` if a Work is
  named, request the trade, offer exactly the counts, confirm, deposit leftovers. Names are the content obj names of
  works.yaml (`obj995` names any obj as a gift).
- **The tally** is the Architect's own client's view: after "Accepted trade." the per-item rise of its inventory, one JSON
  line per trade in `.tui/architect-tally.jsonl` on its pod's volume.
- **`works.py sync`** (every 10 min from the host crontab: `scripts/works-sync.sh`) reads it and writes each Work's status:
  - aspect `house/item` is delivered up to its qty, the Work named by the deliverer first, then the Works that ask that
    house that item in build order (blast-furnace, farming, slayer, abyss-essence-pouches, castle-wars). The surplus,
    an item off the list, or a trade from a non-faction account is a gift (`status.gifts`).
  - **`paid` = the mean over the Work's aspects (those with a qty; the Unbanked's waived share has none) of
    min(1, delivered / qty)**, as a percentage.
  - `phase`: Pending (no buildHours) -> Open -> Paid at 100%. Built and Unlocked are never set by sync.
  - stage posts at 25 / 50 / 75 / 100 % (recorded in `status.stagesPosted`, rolled back if the post fails), naming the
    house whose delivery tipped it. `sync --dry-run` prints the patch and the posts.

## Commands
- `bots/tools/works.py plan --hours slayer=48,...`: set build times, compute the tolls, and apply.
- `bots/tools/works.py show`: the tolls, and what each house owes.
- `bots/tools/works.py sync [--dry-run] [--tally FILE]`: tally -> status and stage posts
- `kubectl --context rsarmy -n rsarmy get works`
