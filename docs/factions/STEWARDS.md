# Stewards, tolls v2, and the RP loop

Status (2026-11-28): design, from the user's answers on the day. It builds on the audit (docs/AUDIT-2026-11-28.md
§4 steps 3–4), docs/factions/WORKS.md (tolls v1, which this replaces), and the lore engine (`swarm::scene`, council.py,
architect.py, the Muster Board).

## The user's rulings (2026-11-28)
- **A project manager decides where resources go:** each house gets an in-world **steward** character, and a
  deterministic **planner** makes the calls. The steward announces them in character on the Muster Board. Claude
  reviews the priorities about once a day.
- **Toll size:** "a mix of high amounts of what we can produce a lot of but still low amounts of things that are
  harder to get."
- **Unique items:** "things like rare drops or high level gear. Like progression could be locked behind one rune bar
  or one rune ore."
- **RP:** Muster Board threads, in-game scenes, and "we need to record videos of the in game scenes for content."

## Tolls v2
Each Work's aspects get a `kind`:

| kind | what | size rule | example |
|---|---|---|---|
| `bulk` | something the house mass-produces today or nearly | owner ≈ 6 h of its **banked** rate; a fitting house ≈ 1–2 h | 8,000 steel bars, 3,000 swordfish |
| `stretch` | common once a new capability exists | ≈ 2 h of the expected rate once built: hundreds to low thousands | 1,000 yew logs, 2,000 fire runes |
| `keystone` | rare drops or high-level gear | **1–5 items** | 1 runite bar, 5 magic logs, 3 dragon bones |

- **The keystones are the real gate.** A Work opens to its build only when every keystone is in. Bulk and stretch
  fill the stage posts (25/50/75%).
- `paid` weights a keystone so the posts read honestly: the keystones together are worth 40% of a Work, bulk and
  stretch share the rest by aspect. A Work can't pass 60% until a keystone lands.
- **Stock banked before the toll counts** for bulk. That's the point of bulk: the houses earned it. The stretch rule
  lives in the stretch and keystone rows.
- **Small design calls, decided:**
  - each aspect states its basis in `note` (rate, level gate, site);
  - every keystone names its source (rocks or monster, levels, quest) and the house's current best level;
  - a keystone must be obtainable on our map today, or by work already on the roadmap.

### Candidate keystones (verified 2026-11-28: see WORKS.md "Tolls v2". Death runes became a chaos talisman, and law and cosmic are 5 each)
| Work (owner) | owner's keystone | why it's a stretch today |
|---|---|---|
| Blast Furnace (Charter) | **1 runite bar** | Smithing 85: the Charter's best is 84. Runite ore needs Mining 85 (best 77) at the Wilderness rocks. |
| Farming (Greenwardens) | **5 magic logs** + **1 magic longbow** | Woodcutting 75 at 13 magic-tree placements; no Warden cuts or banks above willow today. Fletching 85. |
| Slayer (Iron Oath) | **3 dragon bones** | Green dragons in the Wilderness; anti-dragon shield or antifire potion; the Steels don't fight dragons today. |
| The Abyss (Ninth Altar) | **25 law runes** + **25 cosmic runes** | Entrana with no gear, plus Troll Stronghold talismans; Lost City and Zanaris. |
| Castle Wars (all houses) | one each: **1 runite ore** (Charter), **1 yew longbow** (Wardens), **1 rune scimitar** (Oath; a drop, the Champions' shop or a smith), **100 death runes, or a Wilderness-altar first** (Altar; verify) | Each is the house's first item of its tier. |

## The stewards
- **One steward a house:** a bot account chosen from the house's members (≤ 12 characters, an RP name). It stands
  at the house's bank as a desk when receiving, and its Bot carries `rsarmy.dev/role: steward`.
- **The planner** (`bots/tools/steward.py plan|run`, in-cluster cron like works-sync) runs every 10 min for each house:
  1. Reads its house's Works (owed, by kind), banked stock across members (Bot status), the measured rates
     (`JOBRATE` once audit F10 lands; xph.py until then), and the house's own needs: supply desks, kits, quest
     supplies (questsupply.rs), pantry.
  2. Allocates by fixed rules:
     - first keep the house running (food, tools, desks);
     - then **reserve** what's owed to open Works, so the house's own consumers can't spend it (audit F3);
     - then consolidate the stock bank to bank to the steward (`stock.rs` notes);
     - then `deliver` from the steward to the Architect (control key, capped, unique tags; audit F2);
     - surplus goes back to progression.
     - **Capability gaps** (a stretch or keystone item no member can make) become **requests**: a job change for N
       bots, a training goal, or a trade ask to another house.
  3. Writes its decisions to the swarm control files (reserve, deliver, job targets) and to one JSON record per run
     (`~/.local/state/rsarmy/steward-<house>.json`, beside works.py's state). Claude can audit it, and the post-writer reads it.
- **Inter-house asks:** a house that lacks an input (bowstrings, talismans, bones) posts an ask. The house that makes
  it answers with a trade through the couriers. The planner on both sides sees the ask as a demand row.
- **The RP layer.** Each steward posts in character on the Muster Board:
  - its orders when they change: "Twelve hands to the yews at Edgeville";
  - each delivery to the Architect;
  - asks to other houses.
  Leaders answer in council (council.py, architect.py `consult`). The posts are written by Claude, not by a local LLM
  (the Chronicler is off), from the planner's JSON record, in the canon (LORE.md + Faction specs).
- **Daily review:** Claude reads the stewards' records and the Works. It changes priorities through a small
  `steward` spec on each Faction (weights, banned jobs, focus), never by hand-editing control files.

## How to run (built 2026-11-28, branch `tolls-v2`)
The verified keystones, the re-sized tolls and the replaced candidates are in docs/factions/WORKS.md "Tolls v2".

**The stewards** (each Faction's `spec.steward.account`, infra/k8s/army/factions.yaml):

| house | steward | why |
|---|---|---|
| Falador Charter | Edda Reeve (a Thief) | A reeve kept the lord's accounts, and the Charter loses no producer. |
| Greenwardens | Lena Reeve (a Woodcutter) | |
| Iron Oath | Tuff (a HideRunner); **proposed 2026-11-28: Ora Steel** (in factions.yaml on branch oath-hunts, not applied) | No Steel leaves the fight. Tuff (HP 10, no coins) can't reach a meeting bank past the boats; see "The giants' big bones". |
| Ninth Altar | Ned Sunstone (a bank ferry) | Not a Voice of the Altar, and not the Mule. |
| Unbanked | none | Only Oathbreaker banks, and he leads. A sworn member made a bank desk would be shunned, and the house owes nothing. |

**Commands** (all dry runs unless `--apply`; context rsarmy):
- `bots/tools/steward.py plan [--house H] [--apply]`: plan every house and print one (or all). For each house it prints
  what's owed by Work and kind, the stock per item (top holders and the source of each count), reserve, keep, surplus,
  the consolidation and delivery entries, the requests, the notes and the events. A dry run also prints the
  control-key patch for each pod.
- `bots/tools/steward.py run [--apply]`: every house. With `--apply` it does three things:
  - merges into each pod's control file `deliver` (only this house's `stw-<house>-NNNNN` entries are replaced; other
    houses' entries and hand-written ones stay), `reserve` (this house's items; 0 releases one) and `steward`;
  - labels each steward's Bot `rsarmy.dev/role=steward`;
  - writes `~/.local/state/rsarmy/steward-<house>.json`, the same directory as works.py's architect-stamps.json.
- `bots/tools/steward.py show [--house H]`: the last records.
- `bots/tools/steward.py post [--house H] [--apply] [--fresh]`: the steward's posts for the events in its record.
  - The events are: orders changed, a delivery seen in the tally, a keystone landed, and asks to another house.
  - Posts go to the Work's build thread (works.py THREAD), with the steward as author.
  - The text comes from templates plus a per-house voice (no LLM). Each post is checked with the council
    validator's proper-noun rule, and a post naming anything outside the canon is printed as REJECTED and not posted.
  - Each event posts once (`posted` in the record). `--fresh` plans now and previews, and never writes.
- **Cron:** `scripts/steward-run.sh [--apply]` runs `run` and then `post` under flock, like works-sync. Since
  2026-11-28 it runs in the cluster as the CronJob `steward` (:07 past each ten; docs/K8S.md "Ops jobs"), as a **dry
  run** (no args, as the host line ran it). Going live is `args: [--apply]` in `infra/k8s/ops/cronjobs.yaml`, after
  toll-plumbing (the `deliver` `to` field and the `reserve` key) is live. One run now: `scripts/ops.sh run steward`
  (`scripts/ops.sh run steward --apply` writes). Records and the `posted` book are on the PVC `ops-state`.
- Tests: `python3 bots/tools/test_steward.py`, `python3 bots/tools/test_works.py`, and `cargo test -p swarm --lib
  architect` (every works.yaml item can be booked).

**How the planner sees stock:**
- Bot `status.bank` (toll-plumbing, 2026-11-28): {works.yaml item name: n}, bank + pack with notes and unnoted summed, read
  each time the bot's bank is open (toll.rs `bank_view`). A bot whose bank this process hasn't seen keeps its stored counts.
  To avoid patch churn, the write key rounds counts to 2 significant figures; the exact counts go out with the next write.
- Packs come from swarm state `bots[].inv` and `fleet.bots[].inv`.
- The pantry is `fleet.pantry`, its owner's pack plus bank.
- The loot runners' banked counts (since the runner started).
- The Smiths' bars are `fleet.qm.bars`. These are unattributed: no holder is exported.
- Per account and item, the largest of these views wins.

**Rules the code adds** (small calls inside STEWARDS.md):
- A Crafter, Smith, Duelist or desk is never a giver, because its pack is working stock. Nor is a Carrier, whose pack is
  in transit (the bar ferry, 2026-11-29), unless it is a loot runner.
- **A pen's loot is the pen house's** (orchestrator's ruling, 2026-11-28). The loot (bones, runes, talismans, the rune
  scimitar) in the bank of a loot runner belongs to the house of the pen it serves: giants and hobgoblins are the Steels'
  kills, so the Iron Oath's. This holds whatever the runner's own label. It covers:
  - the current runners (`fleet.loot_runners`);
  - former runners (`FORMER_LOOT_RUNNERS`: Bo Chandl, the giants' runner until 2026-11-28, now a Fisher with 11,856 big bones);
  - every runner a record has seen (`lootHolders`).
  The steward consolidates it to that house's steward, because works.py credits a delivery by the giver's label. The
  runner's own banking (a Fisher's swordfish) stays with its label. This is consistent with the bar-ferry rule: a current
  runner is a giver; a former one that became a Carrier is working stock, and its old loot waits.
- **Direct givers** (`DIRECT_JOBS`: the Mule) deliver to the Architect themselves, with no hand-over to the steward. The
  Mule's bank is the Altar's store, and it already stands at Edgeville. Found 2026-11-29: the planner had planned Talc →
  Ned Sunstone 296,000 body runes 16 times. Ned is the Altar steward, but he mines essence, so the receiver answered "not
  now: region Mine", and every hand-over was abandoned after 20 min. His own 62,000 entry (from a 400,000 pack carried
  in the mine) held the item's one Architect slot. Now a live consolidation of a direct item, and the steward's own
  Architect entry for it, are cancelled (`dropped`), and only the steward's own entries move its book. Runelord's pack is
  still working stock.
- **The wood tolls deliver direct too** (`DIRECT_ITEMS`, W2 2026-11-28): a Woodcutter's banked maple and magic logs and the
  Bowyer's strung yew and magic longbows (swarm wood.rs), by Bot status.bank only. The maples and magic trees bank at Seers',
  two boats from the east, and a hand-over there would need Lena Reeve on the same booth. A keystone holder of 1 is worth a
  trip; other items from 500. The Bowyer spins its own bowstrings, so GAPS no longer asks the Charter for them.
- **The steel set-aside:** a Smith's own bars, by Bot status.bank, over stock.rs `XP_RESERVE` plus a pack (`SMITH_FLOOR`:
  steel 4,028, mithril 1,028) are house stock the steward may collect. Today that is the xp lead, Zed Cooper (8,188 →
  4,160 collectable). Like the Mule, it delivers **direct to the Architect**. Credit follows the giver's label, and a
  trade with the desk is one-sided and proven. A hand-over to the steward needs both at the booth, and none had completed
  by 2026-11-29: Edda Reeve's receiver starts, but no `done` line was logged. Parking the xp lead there would move the
  bar-ferry harm onto it. xp mode smiths only bars over XP_RESERVE plus the reserve, so with the reserve in force they sat
  idle. A Smith's pack (the furnace load) and every Carrier stay working stock. The `fleet.qm.bars` aggregate is no
  longer added once status.bank names the holders: it is the same bars, counted twice (46.8k steel against ~26k real).
  - **Still short:** about 4,200 of the 13,500 steel owed is collectable this way.
  - **Built: the toll pile** (branch `charter-smithing`, 2026-11-28; swarm `tollpile.rs`). See "The toll pile" below.
- **The toll pile** (W3). The furnace output above the anvils' needs moves into the Quartermaster's bank, bank to bank, with no
  new station:
  - A furnace Smith (`anvil == Some(false)`) between loads, whose bank holds more of a pile bar than its ferry floor (`PILE`:
    steel 300, mithril 40; at least 100 / 20 a hand-in), while the pile is under `reserve.<bar>`, withdraws that bar as notes at the
    Falador west booth. It then hands `n` to the Quartermaster at the qm_in desk, three tiles away, and banks the rest again.
  - The Quartermaster banks the notes with its junk, so its Bot status.bank shows the pile. The room is
    `reserve − pile − hand-ins in flight`. A hand-in not traded within 10 min is given up, and that Smith waits 15 min.
  - The pile counts in fleet.rs `bar_counts` (`made`), so the xp and book gates see the reserve covered and the anvils' book
    never stalls on bars that moved into it.
  - steward.py `PILE_JOBS`: the Quartermaster's steel_bar, mithril_bar, mithril_ore, runite_ore and runite_bar are house stock.
    It delivers them **direct to the Architect**, like the Mule; its smelting ore stays working stock. The larger direct holder
    goes first, the pile or the set-aside Smith, one Architect entry per item at a time. A direct delivery never exceeds the
    reserve, so the keep is never delivered.
  - **The ore reserve yields to a bar row** (`BAR_ORE`). The mithril bars still to smelt (keep + owed − held: 500 + 390 − 735 =
    155 on 2026-11-28) are left out of the mithril ore reserve and its delivery, so the smelters get that much ore and the rest
    stays unsmelted.
  - Status: `fleet.toll_pile` ({bars: {held, reserve, room}, inflight}). Log lines: `TOLLPILE <smith>: N of its M steel_bar out as
    notes…`, `… handed N …`, `… gave up …`, `… the pile is full …`.
  - While it delivers, the Quartermaster's desks pause (~4 min, Falador to Edgeville and back). That is a few trips in all.
- A move must be worth a trip: at least 500 for bulk, and a twentieth of what's owed.
- Deliver entries are capped at 50,000 items, or 400,000 for runes and shafts (one stack each), with 3 new entries per
  house per run.
- An entry stays in flight until the house's delivered total rises past its base, and is dropped after 45 min. A new
  entry always gets a fresh tag, so the `from>items#tag` key that deliver.rs marks done is never reused.
- **One Architect entry per item is in flight at a time**, so each one settles on its own rise of the tally.
- **The steward's book.** The steward banks what it receives, and its bank isn't visible. So the record keeps a `book`:
  - plus what a settled consolidation brought;
  - minus each delivery issued;
  - plus a delivery that expired unseen;
  - zero after a short delivery.
  The steward's stock is the larger of its pack and its book.
- **Orders** are announced when the standing requests change, at most every 6 h. The reserve is left out, because it
  moves every run.
- **An ask is a demand row** on the house asked (`asked` in its record and its orders post).
- `--apply` refuses to run while the live cluster still lacks the v2 Works or `spec.steward`, which the planner then
  reads from the repo. Otherwise works sync would book v2 items against v1 specs.

## Control keys
The planner drives the swarm only through the control files (`scripts/swarm.sh ctl '<json>'`, merged into each pod's
`.tui/rcarmy-control.json`, polled every 2 s; parsed in `bin/rcarmy.rs` `read_control`). Objects merge key by key, so a key
once written stays: clear a reserve item with `0`, a list with `[]`. What each pod applied is in its status JSON under `toll`.
- **`"deliver"`** (deliver.rs), every job, fleet jobs included:
  `"deliver": [{"from": "<account>", "items": [{"item": "<obj name>", "n": N}], "work": "<work id>", "tag": "<unique>"}]`
  - `item` is an Architect item name (architect.rs `ITEMS`: steel_bar, mithril_ore, yew_logs, maple_logs, big_bones,
    swordfish, willow_longbow, willow_shortbow, the runes) or `obj<id>`. `work` is optional; `tag` makes the key unique.
  - Goes into the giver's pod. The giver goes to the Edgeville bank, banks its non-essentials if the pack is too full for
    the notes, withdraws as notes, trades the Architect at its stand, and banks the leftovers. A short stock delivers what
    exists. A finished key is kept in `.tui/deliver.json` and never runs twice. MAX_TIME (30 min) without a trade:
    abandoned, retried after 10 min.
  - It starts only at a safe moment and then owns the bot. In the fleet (`fleet::think`): no trade window now or in the last
    2.5 s, no fletch or bank batch running, no desk turn. In the RC/Steel loop (`rcarmy`): no trade, no desk turn, the Crafter
    between trades, a Steel between fights and meets. While it runs, every role tick yields.
  - With no `to`, or `to` the Architect, the receiver is the Architect. With `"to": "<account>"` (the planner's consolidation
    to its steward), each item becomes one `handover` entry. handover.rs runs both sides at the entry's meeting bank, as notes
    for a notable item, keyed `<tag>:<item>`. Only handover has a receiving side for any account.
    - `"bank": "<bank name>"` (one of the raw handover's names below) is the meeting bank; without it, Edgeville; an unknown
      name drops the entry. steward.py writes the **giver's nearest bank** (straight line from its state `pos`, booths from
      fleet.rs `BANKS`): "bank to bank", the goods stay where they are and the receiver comes with its coins (the boats). It
      also fills the bank into a live entry issued without one, which restarts that errand at the new bank. Ned Smith at the
      fishing guild meets at Ardougne: Edgeville was over White Wolf Mountain, refused 23,665 times (2026-11-28).
    - A side whose trip to the meeting bank web walking refuses (no safe path) ends the errand at once with one line,
      `HANDOVER … REFUSED, no way to the <bank> bank (…)`, and waits `REFUSED_RETRY` (60 min), or less if the bank changes
      (the wait is keyed by entry and bank). A delivery to the Architect does the same (`DELIVER REFUSED, no way to the Architect`).
    - The steward's pod must also get the entry. steward.py does this: `rpod` is the steward's pod, and `control_patches`
      writes the entry into the giver's and the receiver's pods.
    - Unlike an Architect delivery, a giver whose pack + bank holds less than `n` gives nothing and ends at once. The planner
      sizes `n` from its stock view.
- **`"reserve"`** (toll.rs), per pod: `"reserve": {"<obj name>": N, ...}`.
  - It is the quantity the house's own consumers must not spend: the house's total across its banks.
  - Approach: each consumer gate subtracts the full reserve from what that gate alone controls. A holder can't see the other
    holders' banks, so the house over-keeps until the steward consolidates, and never under-keeps.
  - Applied where the audit found stock drained:
    - xp smithing keeps `XP_RESERVE + reserve` (stock.rs `xp_bars`, `xp_room`);
    - the Quartermaster hands smelters only ore over the reserve (fleet.rs `qm_smelt_load`);
    - the pantry gives couriers only cooked fish over its own reserve plus the toll (pantry.rs `reserve`);
    - while `big_bones` > 0, every Steel banks its big bones through its pen's loot runner instead of burying them
      (farm.rs `buries_obj`).
  - deliver and handover never read it: they are the paths meant to spend it.
- **`"steward"`** (toll.rs): `"steward": {"<house faction id>": "<account>"}`. It records the steward of each house; it is
  shown in status `toll.steward`, and `toll::is_steward` keeps the steward off the toll wood crews (wood.rs).
- **`"fleet": {"crews": {...}, "bows": {...}}`** (wood.rs, the wood pod): `crews` sets a toll wood tier's crew by site name
  (`{"trees_maple": 6, "trees_yew": 2, "trees_magic": 2}`, the site's own `crew` when absent); `bows` is how many strung bows
  the Bowyer keeps banked (`{"yew_longbow": 1, "magic_longbow": 1}` when absent). The planner doesn't write them yet: its
  job requests ("6 Woodcutter to the maples") are the same numbers.
- **`"altars"`** (altar.rs, the N-altar rune line; skill rc-army "Altar crafters"): `"altars": {"<account>": "fire" | "earth" |
  "water" | …}` in the crafter's pod (swarm-rc). Each account becomes an altar crafter (status job "Altar") working that site
  solo from its own bank; `{}` sends them back to mining. "Altar" is in steward.py `DIRECT_JOBS`: a crafter delivers its own
  runes to the Architect. Its status `altars` ({account: {site, working, level, talisman, want, bank_ess, runes_banked}}) is
  what `talisman_moves` reads: a crafter whose `want` is its site's talisman is handed one, from the account whose Bot
  status.bank shows most of it (`fire_talisman`, `earth_talisman`, `water_talisman`: toll.rs VIEW_EXTRA), as a raw
  `handover` entry tagged `stw-tal-…` in the giver's and the crafter's pods (only those entries are replaced; hand-written
  ones stay). It settles when the crafter reports the talisman and is re-issued under a new tag after 30 min.
- **A raw `"handover"`** (handover.rs), for a hand-written move (the planner uses `deliver` + `to`):
  `"handover": [{"from": "<holder>", "to": "<steward>", "obj": <base obj id>, "n": N, "bank": "<bank name>", "noted": true, "tag": "<unique>"}]`
  - `obj` is the numeric base id (steel_bar 2353, mithril_ore 447, big_bones 532, swordfish 373, yew_logs 1515, maple_logs
    1517). `noted: true` moves it as notes (obj + 1); runes stack and need no `noted`.
  - `bank` is one of: falador west, falador east, draynor, edgeville, varrock west, varrock east, ardougne, yanille.
  - Put the **same entry into both pods' files** (giver's and receiver's), even when they are the same pod.
  - Done keys are kept in `.tui/handover.json`. MAX_TIME is 20 min.
  - In the fleet, every job runs it from the same safe point as `deliver`. The food couriers and woodcutters keep their own
    calls. A bot runs one errand at a time: a handover never starts while a delivery runs, and the reverse.
- **The giants' big bones** count for the Iron Oath:
  - the giants loot runner is drafted from the online `iron-oath` Hide Runners (Coral, Tuff), keeping one at the cows;
  - a Charter runner (Bo Chandl) hands the pen over once its pack is empty and goes back to site work;
  - it needs the kube view's `rsarmy.dev/faction` labels: with no labels, nothing changes;
  - 2026-11-29: the loot rule above now does this. Bo's big bones are Oath stock, and the planner consolidates them to
    Tuff, who is online again. The note below is kept for the history.
  - On 2026-11-28 Coral and Tuff were not online: their Bot status was last seen 7–8 days earlier, and they are not in swarm-0's
    live list. So the swap won't fire, and Bo Chandl keeps the pen. Until an Oath Hide Runner is online, the planner must move
    Bo's banked big bones to the Oath steward on every run, as a `deliver` with `"to"` (Bo → steward, big_bones). Bo is
    labelled Charter, so the planner has to treat his big bones as Oath stock, or they count as Charter gifts. The Oath
    steward (factions.yaml) is Tuff, who is offline too, so this move can't complete until an Oath account is online.
  - **Why Tuff can't complete it (W4, 2026-11-28, read live):** Tuff is online at the cow desk with base Hitpoints 10, an
    empty pack and no coins. Bo Chandl fishes at the guild, so the meeting bank is Ardougne. For a 10-hp bot web walking
    refuses that trip without the boat fares ("exposed 1716 > 330"); with 60 coins it is 274 s at risk 234. So the hand-over
    ends as `HANDOVER … REFUSED, no way to the ardougne bank` and waits 60 min, every time. Coral is the same (HP 10). Also,
    the live CronJob's ops image predates the loot rule: its run counts 3,342 big bones (the Steels' banks) and plans no Bo →
    Tuff move, while the repo's planner counts 15,212.
  - **Proposed (not applied): the Oath steward becomes Ora Steel.** She is a Steel at the Edgeville dungeon giants (HP 61,
    Prayer 43). She is sturdy, so Ardougne is a 7-min walk at risk 43 with no fares. She already banks 505 big bones, which
    the planner counts as the steward's own stock, so the first Architect delivery (300) needs no hand-over at all. The cost
    is a few errands a day for one of eight Prayer-43 Steels. It is one line in factions.yaml (`steward: {account: Ora Steel}`),
    to apply with the next Faction sync. Ned Steel leads, and the hunts (swarm hunts.rs) take the other strong Steels first.
- **The Oath hunts** (swarm `hunts.rs`, W4): two more farm pens, `dragons` (green dragons, Wilderness 37, Prayer 37:
  Protect from Magic) and `firegiants` (deep Wilderness dungeon, Prayer 43: Protect from Melee). Their loot goes to the
  hobgoblins' loot runner, who banks it at Edgeville. The planner reads it as the Oath's (PEN_HOUSE "hobgoblins") and
  consolidates it to the steward there.
- **The Architect** banks between turns once fewer than 4 slots are free. Its PM work claims persist in
  `.tui/architect-claims.json`. `works.py sync` merges every swarm pod's `.tui/architect-tally.jsonl`, deduped by row
  content, so moving the `architect` group keeps the rows.

## Charter mining (W3, branch `charter-smithing`, 2026-11-28; swarm `minetrain.rs`)
- **Clay for the potter (iteration 12).** The ninth altar's Crafting trainer (potter.rs) needs ~2.4k clay for Crafting 46 and the Quartermaster held none.
  `steward.py clay_request` adds an open Digger order to the Charter's record (`job` request, item clay, `site_key` = `CLAY_SITES`, `bots` = `CLAY_DIGGERS`, level 1) while the potters' xp-to-46 (18 xp a bowl), less their banks and the QM's clay notes over `CLAY_KEEP`, is above 0.
  It reaches the pods' `orders` control key like the mithril order (fleet.rs `order_gaps_with`, the order's own `house`) and closes itself once the clay is held; `potter_moves` then hands the notes over. A test pins the site names and one Digger a rock.
- **The mithril ore toll.**
  - Ore demand: fleet.rs `ore_gaps` reads the Quartermaster's stock over the reserve, and weighs a reserved ore 3× its mix need
    (`TOLL_ORE_WEIGHT`). Before this, the 1,004 reserved mithril notes read as a full stock, and no Digger was sent to mithril.
  - New Digger sites (gen-fleet-sites.py): the Wilderness mithril.
    - `mithril_pirates_hideout`: 4 rocks, webwalk risk 34.
    - The hobgoblin mine's two groups, 15 and 4 rocks, inside the Oath's hobgoblin pen. There DANGER and the 120 trip-risk cap
      are waived (risk 161–291, under the walk's 330). Each group is capped at `PEN_CAP` 6 Diggers until a live run shows they mine
      and don't just flee the hobgoblins.
- **Mining 85 training.**
  - The Charter's best was Mining 77, at ~3k xp/h on the guild coal.
  - The `train_iron_*` sites are 3–4-rock iron spots worked by one Digger with no home rock, the ore dropped (132k iron in stock).
    With a rune pickaxe that is about 25k xp/h (read from mine.dbrow: iron respawn 20 ticks × the player-count scale, pickaxe rate
    2). It has not been measured yet.
  - The sites: Varrock east at min 77, Fight Arena north and south at min 76 (on the hub side). Their level band beats every ore
    site, so the best Diggers are dealt them and rebalance promotes them.
  - A Digger leaves its training site at 85 (`deal_ok`).
- **The runite keystone run.**
  - `runite_wilderness` (3060,3884, Wilderness level 46): min 85, cap 1, flush 1 and haul 1 to the Quartermaster.
  - It is dealt by its level band, above training, while the fleet holds fewer than 2 runite ore (`KEYSTONE_ORE`), and `runite` is
    one of the Quartermaster's trades.
  - The first ore is the Castle Wars keystone, delivered direct.
- **Decided (user, 2026-12-01): the runite bar's smelt.** Smithing 85 is only Zed Cooper, the anvil xp lead, so "single-station
  roles" says he never goes to a furnace. The user chose both, in order:
  - this keystone: (a) a one-off keystone trip: the ore and 8 coal to Zed, smelted at the nearest furnace, delivered at Edgeville.
    It is an exception for the mission, not a role flip: Zed returns to the anvils after;
  - long term: (b) wait for a furnace Smith to reach 85 (best 77, Una Wright), and the furnace order serves itself from then on.
  Nothing is built for the trip yet; it is days out behind Mining 85.

## Scenes and video
- **Milestones are scenes:**
  - a keystone delivered (the steward hands it to the Architect with the house watching);
  - a Work's stages at 25/50/75/100%;
  - a feature unlocked (a ribbon-cutting at the site);
  - councils.
  Scripts go through the existing validator (whole sentences, 80 characters or fewer, canon names) and run on
  `swarm::scene` across the pods.
- **Recording** (`bots/tools/record.py` or a `recorder` pod):
  - A camera account (staff ≥ 2, not on any roster) logs into the webclient (`/rs2.cgi`) in headless Chromium
    (Playwright).
  - It uses `::spectate <cast member>`, or stands at the scene's mark, and records the scene from `gather_at` to
    `end_at` plus a margin, at 1280×720.
  - The output is MP4 (H.264) in a host directory outside git (`~/rsarmy-videos/<date>-<scene-id>.mp4`), with a
    sidecar JSON holding the script, cast and Work.
  - It triggers itself from the scene entries in the control files. No hand-starting.
  - It is checked against the client API freeze: it uses only the real webclient, and no server change beyond the
    existing `::spectate`.
- The first exit: council-2, or the first keystone hand-off, recorded end to end, with the file playable and the
  lines legible.

## Build order
1. **Delivery plumbing** (audit F1, F3, F4, F6, F7, giver full-pack): the fleet delivery hook, reserves, the bones
   moved to an Oath account, a durable tally.
2. **Tolls v2** (schema `kind`, the keystone gate and weighting in works.py sync, the CRD, works.yaml re-sized from
   banked rates) and **the steward planner**, with Muster Board posts.
3. **The recorder**, plus the scene hooks on milestones.
4. **Capability for the stretch and keystone rows**, slice by slice, on the toolkit (audit §4 step 6). Each row the
   steward reports as a gap is a candidate.
