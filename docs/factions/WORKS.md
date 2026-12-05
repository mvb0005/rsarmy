# Works: what the Architect asks to unlock each feature

Status (2026-11-28): **tolls v2** (below) replaces the v1 sizing. The v1 sections are kept, marked superseded, for
the user's rulings they record. The delivery side and works-sync are unchanged except for the paid formula. The
stewards who pay the tolls are in docs/factions/STEWARDS.md.

## Tolls v2 (2026-11-28, branch `tolls-v2`)
User, 2026-11-28: "a mix of high amounts of what we can produce a lot of but still low amounts of things that are
harder to get", and "things like rare drops or high level gear. Like progression could be locked behind one rune bar or
one rune ore."
- **Each aspect has a `kind`** (the Work CRD enforces it):
  - `bulk`: what the house banks today. The owner gives about 6 h of its banked rate; a fitting house gives 1 h, or
    2 h on Castle Wars. Stock banked before the toll counts.
  - `stretch`: about 2 h of the expected rate once a new capability is built, **on top of every house's current stock of
    it** (the aspect's `stock`, 2026-11-29), so existing stock never covers a stretch and it needs new production.
  - `keystone`: 1–5 rare drops or high-level items, set by hand.
- **Sizing:** `qty = rate × hours` (a stretch: `stock + rate × hours`), rounded up to 2 significant figures (`works.py plan`). A keystone is never resized.
  buildHours no longer sizes anything; it only marks a Work Pending until it has an estimate.
- **paid:** the keystones together weigh 40%, and bulk plus stretch share the other 60%. Each group is the mean of
  min(1, delivered/qty) over its aspects. Paid stays at or under 60% until one keystone is in full, and under 100%
  until all are. status.keystonesLanded lists the keystones in full. Stage posts are as before, so the 75% post waits on
  a keystone.
- **The owner still carries most.** In house-hours the owner gives 6 h plus its stretch and keystones; each other
  house gives 1 h.
- **Each aspect's `note`** gives its basis: the measured rate and how it was measured, or the level gate, the site, and
  the house's current best level.

### Banked rates (measured 2026-11-28 over 234 s: xph.py and the swarm-state deltas; audit §2)
| house | item | rate/h | basis |
|---|---|---|---|
| Charter | steel bar | 1,500 | mithril bars +385/h at a 4 : 1 steel : mithril furnace mix. The net bank is ~0 because xp smithing spends the surplus (audit F3). 23.8k in stock. |
| Charter | swordfish | 950 | 11 harpooners, median 8,595 xp/h ÷ 100. 28.4k cooked in the pantry. |
| Charter | mithril bar | 390 | fleet.qm.bars delta |
| Greenwardens | arrow shaft | 50,000 | Gross is ~212k/h (42 normal-tree cutters). They're banked from packs, but the bank isn't exported, so this is sized at a quarter until JOBRATE (audit F10). Logs and bows are dropped, so shafts are the Wardens' only bulk. |
| Ninth Altar | body rune | 62,000 | Runelord, RC 99, ×3 runes per essence, +3,957 in 230 s. Banked through the Mule (72.1M muled to date). |
| Iron Oath | big bones | 300 | The giants loot runner, +18 in 234 s; the audit measured ~320/h. |

### The tolls
| Work (owner) | Charter | Greenwardens | Ninth Altar | Iron Oath |
|---|---|---|---|---|
| Blast Furnace (Charter) | **bulk** 9,000 steel bars (6 h); **stretch** 2,500 mithril ore; **keystone** 1 runite bar | bulk 50,000 arrow shafts | bulk 62,000 body runes | bulk 300 big bones |
| Farming (Greenwardens) | bulk 1,900 swordfish (2 h) | **bulk** 300,000 arrow shafts; **stretch** 2,000 maple logs; **keystones** 5 magic logs, 1 magic longbow | bulk 62,000 body runes | bulk 300 big bones |
| Slayer (Iron Oath) | bulk 1,500 steel bars | bulk 50,000 arrow shafts | bulk 62,000 body runes | **bulk** 1,800 big bones; **keystone** 3 dragon bones |
| Abyss + pouches (Ninth Altar) | bulk 390 mithril bars | bulk 50,000 arrow shafts | **bulk** 380,000 body runes; **stretch** 18,000 fire, 5,000 earth and 15,000 water runes; **keystones** 1 law talisman, 1 cosmic talisman | bulk 300 big bones |
| Castle Wars (everyone; Unbanked waived) | 3,000 steel bars; keystone 1 runite ore | 100,000 arrow shafts; keystone 1 yew longbow | 130,000 body runes; keystone 1 water orb | 600 big bones; keystone 1 rune scimitar |

### Keystones, verified in content and live levels (2026-11-28)
| keystone | source | the house's best today |
|---|---|---|
| runite bar | Smithing 85 plus 1 runite ore (Mining 85) from the Wilderness rocks (3059,3885, level 46) or the Heroes' Guild | Smithing **85** (Zed Cooper), so the ore is the gate: Mining 77 (Bram Miller) |
| runite ore | the same rocks | Mining 77 |
| magic logs | Woodcutting 75 at 13 trees (Seers', the Gnome Stronghold, Tirannwn) | WC 85 (Rhea Hewer); nobody banks logs today |
| magic longbow | Fletching 85 to string (stringing/bows.dbrow), plus a bowstring | the 80–84 band (best 80, Kai Tanner, ~1.09M xp short); the Bowyer (wood.rs, W2) spins its own bowstrings |
| dragon bones | green dragons, combat 79, 5 spawns at Wilderness level 37. No antifire in rev 274; the shield needs Dragon Slayer started. Protect from Magic caps the fire at 10 (dragon.rs2). Every kill drops the bones: 3 kills. Hunted by the `dragons` pen (swarm hunts.rs). | Prayer 43 (Pip Steel); best Steel 65/66/55 |
| rune scimitar | the fire giant drop, **1/128** (fire_giant.rs2: `$random < 7` after `< 6`; corrected 2026-11-28, it read 3/128): the deep-Wilderness dungeon (5 spawns; the Waterfall dungeon's 10 are behind the quest door, no web-walk path). Smithing it needs 90. Hunted by the `firegiants` pen (swarm hunts.rs). | Smithing 85; best Steel 66 attack, 8 Steels at Prayer 43 |
| yew longbow | Fletching 70 plus a bowstring | the 75–79 band (56 Wardens) |
| law talisman | Troll Stronghold's reward, or Dunstan after it (quest_troll.rs2, death_smithy.rs2); obj 1458, no note form | open on 2 Steels: an ask to the Oath, handed to an Altar account |
| cosmic talisman | a casket, 8/128 (memberfish.rs2); caskets come from big-net fishing (Fishing 16) | the Altar's Fishing is 1: an ask to the Charter's fishers; 3 caskets sit unopened |
| water orb | Charge Water Orb (Magic 56) on the water obelisk (2844,3422, through Taverley Dungeon), an unpowered orb (Crafting 46: ~2.4k more clay for the potter, mined by the Charter's 2 Diggers at `clay_rimmington` on the steward's order, iteration 12), 3 cosmic + 30 water runes | Magic: the Altar's best is 1, the world's 51 (Wren Chandl) |

**Re-checked against `status.bank` and the saves (2026-11-29, branch `requirements`).** The first check read packs only. The
banks (Bot status.bank, and the login server's saves: bank, pack and worn, 1,588 accounts) showed three keystones and four
stretches already held, mostly as drops in the loot runners' banks (Bo Chandl, Gwen Miller):
- **Keystones re-picked** (a keystone must be held by no bot today and be obtainable on our map):
  - law runes ×5 (2,531 held) → **1 law talisman**;
  - cosmic runes ×5 (1,538 held) → **1 cosmic talisman**;
  - chaos talisman (26 held: Bo Chandl 20 from the giants' gem table, 5 Steels) → **1 water orb**.
  Every other keystone (runite bar and ore, magic logs, magic and yew longbows, dragon bones, rune scimitar) has 0 holders.
- **Stretches re-sized** to all houses' stock plus 2 h of the expected rate:
  - mithril ore: 1,440 held → 2,500;
  - fire: 15,295 held → 18,000;
  - water: 12,496 held → 15,000;
  - earth: 2,905 held → 5,000.
  Maple logs (0 held) stays 2,000.
- **architect.rs `ITEMS` can't book the three new keystones yet.** Rust needs `("law_talisman", 1458, false)` (it has no
  note form: obj 1459 is a placeholder), `("cosmic_talisman", 1454, true)` and `("water_orb", 571, true)`. Until then the
  architect test `every works.yaml item can be booked` fails and a delivery would be tallied as a gift, so those ids ship
  before works.yaml is applied.
- The table of every row, with owners and next steps, is docs/factions/REQUIREMENTS.md (`bots/tools/requirements.py`).

Replaced (2026-11-28):
- **Death runes** (the Castle Wars candidate). Rev 274 has the death altar's inside, but its ruins
  (`deathtemple_ruined`, loc 2462) are placed nowhere, and death runes come only from drops.
- **5 chaos runes**, the first replacement. 610 chaos runes already sit in packs from drops, so they gate nothing;
  the chaos talisman is the key to that altar instead.
- **Law and cosmic: 5 each, not the candidate 25.** Keystones are 1–5 items.

The new items are in architect.rs `ITEMS` (cert = obj + 1, checked in obj.pack). A test there fails if works.yaml asks
for an item the desk can't book. **Deploy order:** the swarm image with the new ITEMS must be live before any keystone
is traded. Until then the item is tallied as `objNNNN` (`toll: false`), and replay keeps it a gift for good.

## The rule (v1, 2026-11-26/27; the sizing is superseded by tolls v2 above, the rulings stand)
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

## Rates (v1, superseded; measured 2026-11-26, `bots/tools/xph.py --secs 120` over swarm, swarm-wood, swarm-rc)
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

## The aspects (v1, superseded by "The tolls" above)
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

## Example (v1, superseded): build times for illustration only, not yet from the specs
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
- **`works.py sync`** (every 10 min, the in-cluster CronJob `works-sync` running `scripts/works-sync.sh`; docs/K8S.md
  "Ops jobs"; one run now: `scripts/ops.sh run works-sync`) reads it and writes each Work's status:
  - aspect `house/item` is delivered up to its qty, the Work named by the deliverer first, then the Works that ask that
    house that item in build order (blast-furnace, farming, slayer, abyss-essence-pouches, castle-wars). The surplus,
    an item off the list, or a trade from a non-faction account is a gift (`status.gifts`).
  - **`paid`** (v2): 40% keystones plus 60% bulk and stretch, with the keystone gate (see Tolls v2). In v1 it was the
    mean over the Work's aspects of min(1, delivered / qty). The Unbanked's waived share has no qty and isn't counted.
  - `phase`: Pending (no buildHours) -> Open -> Paid at 100%, so every keystone is in. Built and Unlocked are never set
    by sync.
  - stage posts at 25 / 50 / 75 / 100 % (recorded in `status.stagesPosted`, rolled back if the post fails), naming the
    house whose delivery tipped it. `sync --dry-run` prints the patch and the posts.

## Commands
- `bots/tools/works.py plan --hours slayer=48,... [--dry-run]`: set build times, size bulk and stretch as rate × hours
  (keystones untouched), and apply. Without --dry-run it resets each Work's status to 0%, so don't run it on a Work
  that is collecting.
- `bots/tools/steward.py plan|run|show|post`: the house stewards (docs/factions/STEWARDS.md "How to run").
- `bots/tools/works.py show`: the tolls, and what each house owes.
- `bots/tools/works.py sync [--dry-run] [--tally FILE]`: tally -> status and stage posts
- `kubectl --context rsarmy -n rsarmy get works`
