# Decisions (ADR log)

Append-only. Format: date, decision, why, how to reverse.

Entries dated before 2026-11-24 are archived verbatim in [decisions/DECISIONS-2026-11-14_to_23.md](decisions/DECISIONS-2026-11-14_to_23.md). Index of the archived entries:

- 2026-11-14: Base on LostCity (2004Scape) Engine-TS + Content + Client-TS
- 2026-11-14: Revision 274 (Nov 23 2004), not 225
- 2026-11-14: Everything runs in a dedicated minikube profile `rsarmy`
- 2026-11-14: Bots are headless Rust protocol clients; Java client never used for bots
- 2026-11-14: Measure before rewriting the server in Rust
- 2026-11-14: MBP access = minikube `--ports` bound to 127.0.0.1 + the Tailscale IP (not `--listen-address`)
- 2026-11-14: Phase-0 boot findings (engine 274 @ 5522cd0c)
- 2026-11-14: Repeatable processes are project skills; a PreToolUse hook guards the MTG cluster
- 2026-11-14: Upstream is a source, not a target; no forks, private mirrors instead
- 2026-11-14: Phases 1 (measurement) and 2 (Rust bot) run in parallel
- 2026-11-14: Main world `world-0` runs `production=true`; bots share it
- 2026-11-14: `::spectate <name>` mirrors a player's packet stream (engine `rsarmy` 359579e1)
- 2026-11-14 (later): Bots get no cheats; fresh accounts skip the tutorial through the guide (supersedes "bots at staff 3")
- 2026-11-14: Player saves live on a `players` PVC in the login pod (fixes saves lost on every deploy)
- 2026-11-14: RC army design (crafter in the Air Altar, runners do Rune Mysteries); no cheats
- 2026-11-14: Random events are solved, not disabled; ferry + haulers for talisman-less runners
- 2026-11-16: Fleet curriculum: generated guides, quests first, no fleet-wide Agility (proposal)
- 2026-11-16: body runes cutover via a runtime site switch
- 2026-11-16: The fleet runs inside rcarmy (one bot runtime)
- 2026-11-16: `/spectate`: login-free spectator sockets plus an engine-side "most interesting" director (engine `rsarmy` a56b6a81, webclient `rsarmy` aea97cd)
- 2026-11-17: Farm mode: the combat family farms cows and chickens; hide runners bank at Draynor (`farm.rs`)
- 2026-11-17: `/spectate` becomes the dashboard: account picker, selected-account stats, army strip; no background fast-forward (engine `rsarmy` 06c1816e, webclient `rsarmy` ccfa423)
- 2026-11-17: The spectate dashboard moves to its own pod (`spectate-web`, :8899) and gains a map view (webclient `rsarmy` a3a7282)
- 2026-11-17: Web walking (`swarm::webwalk`) and the first tick-scheduled action (`Action::Travel`, `swarm::sched`)
- 2026-11-17: The whole fleet travels by web walking (hard cutover)
- 2026-11-17: Quester runs use server accounts + explicit password, with batch orchestration and quest inventory banking
- 2026-11-17: The hide desk moves onto the shared trade engine (`swarm::desk`); the army's `Desk::Hides` is gone
- 2026-11-18: The RC army on a schedule: beat dispatch, walking ferries, talisman transports, event-driven fast path
- 2026-11-18: Web walking danger is level-relative for sturdy bots
- 2026-11-18: A sturdy bot's risk budget grows with the food it carries
- 2026-11-18: A generic courier (`Job::Carrier`), and its first phase trains Magic
- 2026-11-18: Supplies v1 (`supply.rs`, `Job::Buyer`), and the Steels train Defence
- 2026-11-19: Debuggability first: one status record, one triage, ship then verify
- 2026-11-19: Bots are Kubernetes resources
- 2026-11-19: Deploys without logouts: a keeper sidecar holds the sockets
- 2026-11-19: Web walking as a service pod
- 2026-11-20: Woodcutters fletch; the shaft crew moves up one-for-one; woodcutters in their own pod
- 2026-11-20: A displaced bank-desk owner releases the desk
- 2026-11-20: Woodcutters claim trees from a catalog, not sites
- 2026-11-21: 100k bots on one server: studied, not pursued
- 2026-11-21: The bot toolkit: planned tools instead of bespoke roles
- 2026-11-21: Toolkit slice 1 shipped: one gather loop, typed exec failures, measured yields
- 2026-11-21: Toolkit design: planner before the step contract, every role as data, the Crafter last
- 2026-11-21: The default kube context is rsarmy
- 2026-11-21: The toolkit's control plane is Kubernetes resources
- 2026-11-21: Dead code killed (user: "we need to focus on killing dead code")
- 2026-11-22: npc attack reach and walls are generated from content
- 2026-11-22: Triage windows start at the pod's last reload; the state tools stream into the pods
- 2026-11-22: Smiths deliver the armour book themselves (user decision)
- 2026-11-22: Couriers carry the armour book; Smiths are furnace or anvil, never both (user decisions)

## 2026-11-25: Slice 2: coal at the Mining Guild, a stock bank of steel and mithril pieces, mithril axes (doc 11)
Small calls made in the user's approved direction (memory `decide-small-design-calls`):
- **Coal:** `gen-fleet-sites.py` now accepts underground rocks (z ≥ 6400) that webwalk reaches from the Quartermaster
  with risk ≤ 120. The site's `min` is the Mining level the way in needs, found by asking webwalk (the guild ladder: 60).
  `coal_falador_underground` has 35 rocks and `mithril_falador_underground` has 5. The dwarven-mine side drops out
  (scorpions, risk 135). Both bank at Falador west, the Quartermaster's bank, not at the nearest booth (Falador east,
  `PINNED`): every load goes straight to qm_in. Hub iron Diggers may now be dealt east ore while their ore is in
  surplus (`hub_surplus`). They earn the boat fares at Yanille first. `recovery::lost` leaves a Digger at an
  underground site alone.
- **Stock (`stock.rs`):** an anvil Smith with no book order smiths the stock's next piece: the one furthest below its
  target, with mithril axes first. Targets: mithril axe 20 (topped up), steel scimitar, full helm, kiteshield,
  platelegs and platebody 60 each, mithril scimitar 60, and mithril full helm, kiteshield, platelegs and platebody 40
  each. Iron for xp is deleted. Pieces move bank to bank as notes. The Smith banks them, and with 10 banked hands them
  to the stationed courier at ware_in. The courier banks them at Varrock west, and with 25 banked withdraws them at
  Falador west and hands them in at qm_in. The QM banks them. The count is the QM's bank plus what's on the way (the
  Smiths' and couriers' last-seen banks and packs).
- **Axes across pods:** the Woodcutters and the Cutler run in swarm-wood, and desks don't cross pods. The courier drops
  ≤ 10 mithril axes on the Cutler's tile. Others see a dropped obj 100 ticks after the drop, and it lies 300 ticks. The
  Cutler takes what its Woodcutters lack, and the courier takes back what's left at 150 s. A drop the Cutler takes none
  of rests the runs for an hour. The Cutler hands the axes out at its knife desk (`KNIFE_STOCK` 24 → 12, to make room).
  The axe rides in the pack: woodcut.rs2 takes the best axe carried, and Attack 1 can't wield mithril.
- Known: with `bots/data/webwalk/` present in a checkout, `events::reflee_when_still_hit` and
  `fleet_fletch::tier_woodcutters_claim_their_own_trees` fail. Both pass without it, on main and on this branch.

## 2026-11-25: Combat shifts train at the recruit pens, on a stateless daily schedule (slice 3 pilot)
The plan named the Duel Arena, but dueling was deleted as dead code on 2026-11-21, so shifts use farm.rs's recruit pens
(cows, chickens: 9 slots, free since the Steels' Attack-20 ceiling); goblins take any overflow. A pilot keeps `Job::Fisher`.
Flipping it to Duelist would have pulled it into quest drafting, the supply book and the hide desk. Pilot i of N starts
i x DAY/N into each UTC day, with no persisted state, so the schedule survives hot reloads. A shift lost to a reload resumes
from what the bot carries or where it stands. Training order: Attack 5, Defence 5, then the lowest. Food: anchovies, which
heal 3 and were added to survive::FOOD and the fleet KEEP. The owner cook keeps up to 6 anchovies inside its 20.
**Surprises:**
- `COM_STAB_DEFENSIVE` was 2284 (stab2, lunge: aggressive). The stab table's defensive style is stab3, 2283, so stab-sword
  Steels never trained Defence.
- Bare-handed fighters need the unarmed buttons (5860/5862/5861).
- The pens' paper load counted questing and stat-less Steels.

## 2026-11-25: Slice 4: the adamant tier (adamantite sites, a coal reserve, adamant stock, raised targets) (doc 11)
Q5 said: once mithril flows, mine adamantite (Wilderness OK). It flowed (the stock went 0 → 556 pieces in 48 min, and every
target was met), so the Smiths were about to idle. Small calls made in the approved direction:
- **Sites from the content, by the generator's own rules plus the Wilderness:** adamantite rocks count where no hostile spawn
  reaches them, Wilderness included, and webwalk risk from the Quartermaster is ≤ 120. Two sites pass. Lumbridge swamp has 2
  rocks. The Pirates' Hideout has 1, in Wilderness 54. Both bank at the Quartermaster's bank: Al Kharid's booth is a 503-tile
  walk, and the Wilderness has none. Rejected: the hobgoblin mine (7 rocks, but 24 hobgoblins 3-5 tiles from every rock; a
  10-hp Defence-1 Digger would flee or die every visit, so "deaths OK" buys no ore). The Dwarven Mine's 3 (king scorpions 2-3
  tiles away, risk 152-161). Al Kharid's 2 (scorpions). Crandor and Edgeville dungeon (no path). Karamja (no bank within 120).
- **Rate is respawn-bound:** 800 ticks a rock, scaled by the player count (about 700 at 484 players), so about 8 ore/h a rock
  and about 25/h for the 3 rocks. Coal is not the gate at this rate: about 150 coal/h of 2k. The mix weight is adamant 1 (of
  steel 4 : mithril 1), which deals adamantite 3-4 Diggers, the rocks' cap.
- **Diggers climb by level:** "ore demand" moves a Digger only off an ore over its share. But 29 of the 30 Mining-70 Diggers
  sat on coal, short itself, so a new "ore level" move lets a Digger climb to a short ore that needs a level its own doesn't.
  A lower Digger refills the coal rock by ore demand.
- **Coal reserve:** the smelters drain the coal notes as they come in (11 on hand), and only one furnace Smith is at 70 (Una
  Wright, 73). So the Quartermaster keeps 6 coal per adamantite note (up to one 10-pack load) back from smelters under 70.
- **Adamant bars only to anvils at 73+:** the courier's bar desk handed out its biggest stack, whatever the bar. A 67 given
  adamant would bank it for good and keep the bar runs going (`smiths_bar`; the level is the stock's lowest adamant piece,
  the med helm).
- **Stock:** adamant scimitar 30 (Smithing 75: Zed Cooper) and med helm 30 (73: Nia Fisher, Zed Sawyer, Zed Cooper). Full
  helm, kite, legs and body (77-88) are listed at 20 each and wait for the levels. **When nothing under target is makeable,
  every target counts double (RAISE)**: the anvils make steel and mithril kits for the recruits' Defence 5 and 20 and keep
  levelling toward 77-88, instead of idling. Training on "the best xp/bar item" would give the same xp, since smithing pays
  per bar, but would make pieces nobody wears.
- **Consumers:** the adamant scimitar joins `duel::WEAPONS` (slash), so a Steel at Attack 30 orders it from the Smiths once
  one holds 2 adamant bars. The adamant sword stays out: its slash+strength is 42 against the mithril scimitar's 41, for a
  shop that stocks 2. Pickaxes stay Nurmof's (45 of 79 Diggers hold rune). The adamant axe waits: the cross-pod drop is
  wired to the mithril axe.
**Surprise:** with the anvils smithing again (RAISE), every stock hand-over failed. A pack of 27 bars and a hammer had no slot
for the noted withdraws ("timed out at op 0", 5 Smiths in 3 min). The hand-over's bank step now banks the bars too (95faca5).
**Live (46 min):** 3 Diggers on 3 rocks; about 12 adamantite (~15/h); the first 4 adamant bars smelted; 0 deaths; tick 150 ms
mean at 484 players.

## 2026-11-25: Talisman farm at the Wilderness hobgoblin mine (farm.rs pen `hobgoblins`)
**Decision:** 6 Steels (hp 40+, att/str 25+) farm nature talismans at the Wilderness hobgoblin mine, fed like the giants,
banking at Edgeville. Talismans are picked up in every pen; law/nature are banked at once, the rest with the next loot trip.
Each Steel keeps them in its own bank; collecting them into one account is the RC follow-up's trade job.
**Why:** no npc drops a law talisman in rev 274 (Troll Stronghold / Dunstan only); nature comes only from the surface gem
table (underground rolls give chaos), and the mine's 26 single-way spawns carry 6 fighters, unlike the 3-5-spawn moss
giant sites at a similar per-bot rate (1/2048 at ~115 kills/h vs 1/1024 at ~57).
**Surprise:** every swarm reload leaves the Steels stat-less for a while, so they walk to the open pens first (~10 min lost
per foreign deploy, twice in the 47-min check). **Live:** ~85 kills/h per Steel, 0 deaths, 0 nature yet (0.12 expected).

## 2026-11-25: Steels buy their own rune gear at the Champions' Guild (supply.rs `guild_plan`)
**Decision:** a new order route, `Route::Guild`. It is placed only when the guild ware beats both the Smiths' and the Buyer's
piece; on a tie the Smiths win, since their piece costs no coins. The Steel fills the order itself: Treasurer coins through
rcarmy's existing coin_out partner block, a webwalk trip through the quest-point door (gen-webwalk `championdoor` rule:
varp 101 >= 32, both ways), one `Shop` step, then it wears the piece and banks the old one. One Steel claims a ware at a
time. A visit that buys the ware, or finds it gone, leaves it alone for 20 min. The spend cap is 1.5M, kept in the ledger
`.tui/rune-buys.json`. The weapon is the rune sword (WEAPONS head), not the longsword. Each Steel buys at most 3 pieces.
**Why:** the Buyer has 0 QP and can't enter. The Steels have ~61. combat-model.py ranks the sword above the longsword at
Attack 40-60 (4-tick against 5-tick attacks), and the sword is cheaper and restocks faster. death.rs2 keeps the 3 priciest
items on any unskulled death, so 3 pieces survive the Wilderness pen.
**Surprise:** the brief's shop "prices" were the .inv restock rates (ticks). The guild's npcs are upstairs, so gen-gear
dropped their shops: it skips spawns off the ground floor. The Buyer is held to ground-floor, ungated shops (`Shop::open`).

## 2026-11-25: Steels loot every pen, bury below Prayer 43, and hand loads to loot runners (farm.rs, courier.rs `loot`)
**Decision:** the farm pickup (`farm::is_loot`) takes coins, runes, arrows, herbs, gems, limpwurt, key halves, adamant/rune
drops, talismans and bones in every pen; iron/steel junk and beer stay down. Below Prayer 43 (`PROTECT_PRAYER`) a Steel takes
its own kill's bones before the next target and buries every bone at once; at 43+ bones are loot. Hides are kept only in the
cows pen. One guild Fisher per Edgeville-side pen becomes a `Job::Carrier` loot runner (site tag `loot_giants` /
`loot_hobgoblins`): it stands empty at a meet spot (giants 3097,9872 by the trapdoor; hobgoblins 3088,3722), answers
`wts loot <slots>`, takes the load in one ToOwner trade and banks it at Edgeville. A Steel asks with ≤ 6 free slots and a load of
≥ 4 slots; coins stay with it (they fund its rune gear). A runner closed or missing: the old bank rule, now from the dungeon too.
**Why:** Ivo Steel (Prayer 43) took nothing at the giants: the pickup wanted only `pen.loot`, and the giants have `loot: 0`.
A full-pack giants Steel never banked either (the loot trip was surface-only), and 15 of 20 Steels carried 13 dead hides.
**Surprise:** the north-door meet tile (3110,9907, risk 161) took a 16-hp runner to 7 hp on its first walk; the trapdoor tile is
risk 6 and still saves the Steel ~20 of 113 ticks one way plus the bank visit. The hobgoblin meet saves ~115 of 133. Every
swarm reload sent about half the Steels on 400-tick walks to the wrong pen (a partial first deal, then Travel runs to its end):
the deal now waits for every online Steel's levels, and a camp trip to a pen no longer dealt is dropped (15 dropped on the first
deploy). Runners also had to hear trade requests on their desk (courier::heard_request), or every turn timed out, and a load may
hold only tradeable kinds (Mae Steel's witches' diary is `tradeable=no`). **Live (35 min, 2 runners):** 10 loads traded in
6-21 ticks each, 0 failed after the tradeable fix; Ivo Steel's load held 7 big bones; 0 pen-to-bank loot trips; below-43
Prayer xp ~8.8k/h fleet-wide vs ~7.7k/h before. Kills/h per Steel could not be compared cleanly: 6 reloads in the window (3 of
them other sessions'), plus rune-gear trips to the Champions' Guild, kept most Steels out of their pens.
## 2026-11-26: Protect from Melee re-armed every 4 frames instead of 1-tick flicks (duel.rs `flick_frame`, docs/PRAYER.md)
**Decision:** a Steel with base Prayer 43+ that is fighting a melee npc (giant 117, hobgoblin 122) keeps Protect from Melee
on for the whole fight. Every 4 frames it sends off + on + OPNPC2 in one batch. The prayer goes off when the fight ends.
- The fallback is to leave it on (`hold`): a toggle that didn't land is retried after 2 frames, and after 3 drops the
  buttons pause for 5 frames.
- Prayer potions are drunk below 8 points when carried. Below 1 point the bot fights unprotected.
- `"flick": "off"` in the control file turns it off (the A/B baseline). The `FLICK` line and `duel.flick` in the status
  show the results.

**Why:**
- The brief asked for windows predicted from the attack anim. But the drain is a 5-tick timer that the last prayer going
  off clears (`prayer.rs2`), so an off+on pair in one `processClientsIn` re-arms it before the npcs run.
- That gives full protection for 0 points with nothing to predict: a second attacker, the flinch, a missed anim or a
  late frame can't let a hit through.
- A predicted 1-tick flick can only match it, and only while the phase holds.

**Surprises:**
- Every toggle runs `p_clearpendingaction`, which nulls the attack target, so the batch must re-send OPNPC2. Without it,
  flicking silently stops the fighter swinging.
- `gettimer` returns the set-clock, not the remaining ticks.
- Other agents' reloads (about every 10 min) reset in-memory measurement windows. The A/B summed the last FLICK line of
  each window from a log capture that re-attaches across container restarts.
## 2026-11-26: attack/strength/defence prayers at zero drain beside Protect; a two-tick re-arm for 3 prayers (duel.rs, docs/PRAYER.md)
**Decision:** every Steel keeps up the best attack and strength prayers for its Prayer level, plus Protect from Melee (43+,
against a melee npc) or else the best defence prayer. That is at most 3 prayers, re-armed so the drain timer never fires.
- 1-2 prayers: all off + all on + OPNPC2 in one batch, every 4 frames.
- 3 prayers: 2 × 3 + 1 = 7 packets is over the server's 5 USER_EVENTs per tick, so the re-arm takes two ticks:
  - `Prep`: the two boosts off. The anchor (Protect or defence) keeps the timer running and guards the npc's roll.
  - `Arm`: anchor off, then anchor and boosts on.
- Prep is read in a tick with no swing of ours: the reply to our own attack anim, else the predictor, else forced at
  armed+3 (a tick of slack).
- Control `"flick_offense": "off"` = Protect only.

**Why:**
- The user asked whether flicking costs anything, and whether the combat prayers can be flicked too.
- Source: every button re-runs `~player_combat_stat` in processClientsIn, before our roll (processPlayers) and the npc's
  (processNpcs). So off→on in one tick reads as on for both. A prayer only needs to be on at the end of processClientsIn
  in the tick of the roll it affects.

**Surprises (each cost points live before it was fixed; four Steels hit 0 and needed the new altar stop):**
- Buttons flip. Stacking a batch on one in flight, or one the server dropped, inverts prayers.
- `p_delay` from bury or eat drops the next tick's buttons.
- A hot reload's 1-3 s gap with nobody re-arming fired the timer, at 2-3 points a deploy.
- A Prep forced at armed+4 left zero slack.
- The first swing of a fight rolled unboosted until the prayer Set rode in the farm's first-attack batch and a 3-frame
  grace kept the set up between kills.

## 2026-11-26: the Steels' food comes by trade from two food desks fed from the guild pantry (courier.rs `food`, questsupply.rs `FOOD`)
**Decision:** the lobster courier became one food-desk module with two desks. `edgeville` (`lobster_out`, target 20k) serves the
farm pens. `falador west` (`food_out`, target 10k) is the bank nearest Burthorpe and serves the questing Steels. Each desk has
its own guild-Fisher courier, who carries pantry note stacks bank to bank. Every Steel food fetch goes through
`questsupply::trip` as a `FOOD` need: the quest ration (`quest::food_short`) and the farm's food pens. The altar trip and the
low-hp gate are excluded. The route is the desk at the Steel's nearest bank, else a PM meet with the central courier at the
Steel's own nearest bank, else the nearest open desk. The own bank is the fallback, after 10 min unserved or 60 s with no desk
known.

**Why:**
- The user saw Steels fetch bananas and cook for themselves: "better food than bananas (and not obtaining it himself)", and
  "move the food from the fishing guild".
- The quest-supply agent's handoff: the same path as `steel_tick`, and a central desk.

**Small calls:**
- A desk serves one kind at a time: the best heal its stock has (`best_kind`, edible.json). The Steel asks for that kind, so
  the two can't disagree.
- A courier refills under 3/4 of its target only while the other desk is up, so both are never away at once.
- The pantry keeps 5000 lobsters (the shifts' food) and 1000 of each other kind.
- Only the central courier does meets, and only while both desks are open.
- `STEEL_MAX` is 15, the largest quest ration in one trade.
- fleet::WOLF_X (2970) counts Falador west as the guild side, so the food module uses its own 2860.

## 2026-11-26: the lore engine acts scenes out in game; Claude writes them, the local Chronicler is off (scene.rs, council.py, docs/LORE-ENGINE.md)
**Decision:** A council is a `scene` in every swarm pod's control file. The faction leaders (each Faction's `spec.leader` with
a Bot) walk to the Edgeville bank and say a validated script in public chat on the node's wall clock, then go back to work.
The script is written by Claude, not by the local model the charter planned (F3). The llama.cpp pod is kept at 0 replicas.
**Why:** The user asked for a council "acted out in game". Measured on the first one, the local Qwen2.5-7B Q4 on 4 CPUs
took 108–189 s per attempt, and its lines were flat and split sentences across speakers. World-0 read 266 ms mean while it
generated (154 ms quiet, on a noisy host). The user asked whether Claude would be better, then had the pod disabled.
**Small calls:**
- Cross-pod with no coordinator, like handover.rs: fixed line times, so pods can't drift. A line more than 20 s late is skipped,
  never said out of order.
- Webwalk decides who can attend. A leader with no path (Ned Steel in a troll cave) is away, and the script leaves them out.
  In game, 3 failed trips also make a bot away.
- Validator: each line is a whole sentence of 80 characters or fewer in the WordPack charset, and every proper noun is in the
  canon (LORE.md + Faction specs). A failed script is regenerated, never trimmed.
- Season 1 frame (user): the existing map only, content in volume, and the edict "no one goes without".

## 2026-11-27: the Unbanked's founding band, and the oath kept, not enforced (swarm::oath, infra/k8s/army/unbanked-bots.yaml)
**Decision:**
- The user seeded the Unbanked directly with 13 accounts: Oathbreaker and twelve sworn. That is a headcount no other
  house has (239 / 124 / 105 / 22). It is a founding cohort, not a reward, and it doesn't reopen "growth is earned":
  later Unbanked recruits still come from accomplishments.
- The Unbanked oath is not enforced. This supersedes the planned server rule "banks refuse `%faction=unbanked`" in
  docs/FACTIONS.md. A sworn member (label `rsarmy.dev/oath=unbanked`) whose bank interface opens, by any path, is
  shunned. The swarm drops its faction and oath labels and records `rsarmy.dev/shunned`, and `factions.py sync` then
  places it by its group (fleet → the Falador Charter).
- Membership comes from Bot labels, read by the swarm's kube controller. There is no new `Job`. Every swarm binary
  parses the roster file, and an unknown job would make an older binary drop the whole roster. So the Unbanked are
  `Thief` in the roster, and the labels change what a Thief does:
  - The sworn drop non-coin items instead of banking them.
  - `bank_first` is off for the sworn.
  - No Unbanked member uses the Charter's treasury desks.
  - The fleet never re-jobs or rebalances an Unbanked member, and they don't count toward a site's load.
- New Bots annotated `rsarmy.dev/recruit` join the roster of the process that owns their group, one per control poll.
  This is the general path for recruits (the recruitment workstream), and the Unbanked are its first use.

**Why:** the user: "they should avoid the bank. we don't need to enforce anything as its an oath and if they use their
bank they will be shunned to join one of the other factions." and "It shouldn't have the same numbers as other factions."

**Small calls:**
- They thieve at the Lumbridge marks, because a thief's death is its heal and the respawn is next door. This fits Season
  1's existing map. A Wilderness site comes with Rogues' Hold.
- Oathbreaker is a Thief for now. He carries no oath label, so he banks his own junk. The clan-bank desk is not built yet.
- Names follow "<Given> <rogue's epithet>", all 12 characters or fewer, and none were in the roster or the DB.

## 2026-11-27: The Architect's delivery desk (architect-desk)
- **One ANY desk, no queue sharing.** The houses run in other pods, so `swarm::desk`'s in-process queues can't hold them:
  the desk takes a new `ANY` load (whatever the partner offers; success = the owner's inventory rose after "Accepted
  trade."), enqueues whoever asks and is in view, and answers one request per turn. Deliveries are real trades; no server
  change.
- **The tally is what the Architect's client saw** (a line per trade in `.tui/architect-tally.jsonl`), never what a giver
  claims. A giver may name its Work by PM (`for slayer`); the claim is stamped on its next trade. The partner's faction is
  read from its Bot label at first sight and remembered, so a later shunning doesn't move paid items.
- **Banks are per account**, so "bank to bank" is a withdraw at the Edgeville booth and a walk of 8 tiles; no carrying or
  teleport. The swarm's first-time cost: a giver that already holds the notes skips the bank.
- **`paid`** is the mean over aspects (with a qty) of min(1, delivered/qty); allocation is named Work first, then build
  order; surplus is a gift. Tested live on tw-castle-wars: 5,000 steel notes 5 ticks, three kinds 15 ticks, 700 runes 11 ticks, a
  gift 5 ticks.

## 2026-11-28: a release branch for the server: world-0 runs only what the bots have earned
**Context:** the user: "Hmm, maybe we need a release branch. I don't want all of our changes to go live just yet because
the bots haven't earned them." The live world image was built 2026-11-18 from content `432876752`. Content `rsarmy` had
since gained the teleport tablets, Tele Other and the later-cache proof imports (the Abyss square, a Falador allotment
with 141 locs), all unearned. Any world deploy, even one for the login-reconnect fix, would have shipped them.
**Decision:**
- Each sub-repo gets a **`release`** branch, which is what world-0 runs. It was cut at what was live, plus fixes:
  engine `4da6c7ca` (= rsarmy: spectate tooling, the flo packer fix, the InternalClient reconnect fix); content
  `432876752` (= live); webclient `5a12c57` (spectate/map tooling only).
- The main checkouts `server/{engine,content,webclient}` sit on `release`. `rsarmy` (integration) moves to
  `wt/<repo>-rsarmy`. `scripts/up.sh` refuses to build unless both checkouts are clean on `release`, and
  `gen-webwalk.sh` reads them, so the bots' map is the live map.
- Fixes go to `release` first, then are merged forward into `rsarmy`. A feature merges into `release` only when its Work
  is Unlocked (toll paid and the user's OK). `rsarmy` is never merged into `release` whole.
- `pins.lock` gains `<repo>_release=` lines.
**Proof:** the release source builds (`docker build`, a separate tag) and boots standalone: World ready, 7322 static
NPCs, the same as live.
**Not the same as the bot side:** bots run main, with no deploy branches (deploy-from-main, 2026-11-28). The bots'
code isn't earned; the world's content is.
## 2026-11-26: the Muster Board lives on our own site; Haiku posts to it from the host's cron
**Decision:** The forum is part of the spectate site (`overseer/web/board.mjs`, SQLite on a PVC, a key for writes), not a
claude.ai artifact. Every 30 minutes `bots/tools/board-poster.py` runs `claude -p --model claude-haiku-5-5 --tools ""` on
the host. Each run gives Haiku each poster's persona and live Bot state, validates the posts, and writes them to the board.
**Why:** The user asked to migrate the forum to our own website. A headless Claude Code run can't reach an artifact's
database (tested: the tool isn't offered), so a scheduled poster needed a board we serve ourselves.
**Small calls:**
- The poster runs on the host, not in the cluster: it uses Claude Code's login on this machine, which a pod doesn't
  have. It is an overseer-side process like a Claude session; the board itself runs in the cluster.
- The validator lets in the game's own names (items, NPCs, places, prayers from `docs/guides/`), because Season 1 is the
  existing map. It rejects only names neither the canon nor the game has.
- Runelord never posts on the board; his word is kept for councils.

## 2026-11-28: tolls v2 and the house steward planner (tolls-v2; docs/factions/STEWARDS.md, WORKS.md "Tolls v2")
- **Kinds and the gate.** Each aspect is bulk, stretch or keystone. The keystones together are 40% of paid. Paid stays
  at or under 60% until one keystone is in full, and under 100% until all are. A Work without keystones is all bulk.
  Why: the user ruled "high amounts of what we can produce a lot of but still low amounts of things that are harder to
  get". Reverse: drop the kinds from works.yaml; with no kinds, paid_pct is the v1 mean.
- **Sizing from banked rates**, rate × hours: owner 6 h, a fitting house 1 h (2 h on Castle Wars), stretch 2 h. Surprises:
  - Steel's net banked rate is ~0, because xp smithing spends the surplus (audit F3). So steel is sized from gross smelting
    (~1,500/h), and the reserve is what makes it real.
  - Body runes bank at ~62k/h, not 20k: at RC 99 an essence gives 3 runes.
  - The Greenwardens bank nothing but arrow shafts (logs and bows are dropped), so shafts are their bulk.
- **Keystones verified in content:**
  - Death runes are out: the death altar's inside exists in rev 274, but its ruins are placed nowhere.
  - Chaos runes are out too: 610 sit in packs from drops. The chaos talisman (the gem table, below ground only)
    replaces them.
  - Law and cosmic are 5 each (keystones are 1–5).
  - The Charter's best Smithing is now 85, so the runite bar's real gate is the ore (Mining 85, best 77).
- **Stewards**, one per house with a toll, never the leader: Edda Reeve, Lena Reeve, Tuff and Ned Sunstone. The Unbanked
  have none: only Oathbreaker banks, and he leads. The planner is deterministic. It writes control keys through
  `swarm.sh ctl` and replaces only its own `stw-<house>-` deliver entries. Tags are never reused, because deliver.rs marks
  `from>items#tag` done forever. The cron (scripts/steward-run.sh) is written but not installed until toll-plumbing ships.
- **Stock visibility is the open gap.** Bot status has no bank counts. The Smiths' 23.5k steel shows only as an
  aggregate, the Runelord's runes are working stock, and the shafts are in packs. So the first runs move swordfish and
  keystones, and reserve the rest. A Bot `status.bank` (CRD field plus writer) unlocks consolidation.

## 2026-11-28: Scene recorder runs on the host; it stands at the mark rather than spectating a speaker (bots/tools/record.py)
- **On the host, as a systemd user unit** (`infra/systemd/rsarmy-recorder.service`), not as a `recorder` Deployment. This
  is an exception to "everything runs in Kubernetes", like `scripts/spectate-feed.py`.
  - The output belongs in `~/rsarmy-videos` on WSL. With the docker driver, a k8s `hostPath` lands inside the minikube
    node container, and getting it out would need a long-running `minikube mount`.
  - A pod would also need a Chromium + ffmpeg image and RBAC for `pods/exec` (to read the swarm control files). The
    host already has the Playwright venv (`~/.cache/rsarmy/recorder-venv`), ffmpeg, kubectl, and world-0 on
    `localhost:8888`.
- **Capture is `canvas.captureStream` + MediaRecorder (VP9, 8 Mbps), then ffmpeg to H.264.** Playwright's own video and
  CDP screencast both capture the page after scaling, at a low bitrate. The canvas stream carries the client's own
  765×503 pixels. Measured on tw-slayer: the browser produced 27–29 fps.
- **It stands at the mark (`::tele`, plus `::setvis 2` on production worlds) and follows only a cast member who has no
  lines.** The engine never sends a player its own public chat (`rsbuf/info.ts` drops the CHAT mask for the local
  player; the client echoes its own lines locally). `::spectate` on a speaker therefore lost every one of that
  speaker's lines, both overhead and in the chatbox, in the first tw test. The cost is that the camera's own avatar
  stands in the middle of the shot. Fixing that needs either a server change (send the CHAT mask to spectated players'
  watchers) or a client change, and both need the user's OK.
- **The default crop is `scene` (the 3D view plus the chatbox), not the bare viewport the spec names.** The client clips
  overhead text at the viewport edge: an 80-character line spoken 4 tiles off-centre was cut in the tw test. Only the
  chatbox keeps a line readable after its 3 s overhead text. The chatbox also cuts past about 470 px (11 characters of
  an 80-character line were lost), so video scripts read best at about 65 characters. `--crop viewport` remains available.
- **Camera One is staff 3 on world-0**, not 2. A new account's tutorial chat panel covers the chatbox. The recorder
  skips the tutorial the way the bots do (`::setvar tutorial 1000`), and that command needs admin.
- **Login is driven blind by the oracle.** It clicks "Existing User" until the username prompt's yellow text shows,
  and treats `/spectate/player` 200 as logged in. Hash-comparing the canvas before and after the click missed the
  change while three browsers were loading.

## 2026-11-28: one site for the army; the spectate pod reads the CRs itself (web-rework, iteration 1)
**Decision:** The spectate site is now one site with a shared shell (`overseer/web/public/site/`: nav banner, light and
dark, the LORE cape colours as house tokens) across Spectate, Map, the Muster Board, Houses, Works, Bots and Incidents.
The pod reads Bots, Factions and Works with its own read-only ServiceAccount (`spectate-web`: get/list/watch on those
three kinds) through `overseer/web/kube.mjs`. That module lists all three every 15 s and serves trimmed JSON at
`/api/{houses,works,bots}`.
**Why:** a host poller (like `spectate-feed.py`) is one more process to keep running on the host. The pod already runs
in the cluster, and with RBAC it reads the API directly with no deps (node:https plus the SA token and CA). One poller
serves every viewer, so page loads never reach the API server. The RBAC lives in `spectate-web.yaml` with every object
named `spectate-web`, so `scripts/spectate-web.sh` applies it and its name guard still holds.
**Small calls:**
- Online counts come from the world's `/spectate/players`, not from Bot `phase`, which reads Busy for nearly every bot,
  or from Faction `status.online`, which is a day stale.
- The house colours follow LORE.md "Outfits" (the capes), not Faction `spec.colour`: the Charter's is teal there. The
  Unbanked's black renders as ash in the dark theme.
- The Works page renders tolls v1 (no `kind`) as one group and tolls v2 by kind (keystones first). Thread links mirror
  `works.py THREAD` and show only when the thread exists on the board.
- The board keeps its 2003 forum look inside the shell, and its HTTP API is unchanged.

## 2026-11-28: the site gets host files by push, on a media volume of its own (web-rework, iteration 2)
**Decision:** scene videos, steward records and the chronicle reach the site by **host push**, as the orchestrator decided.
The site (`overseer/web/media.mjs`) takes authenticated PUTs and stores them on a new PVC, `spectate-web-media` (10Gi, at
`/media`). The host side is `bots/tools/site_push.py`:
- `record.py shoot` uploads each video after transcoding (`--no-upload` skips it);
- `steward.py` pushes each record it writes;
- `site_push.py chronicle` is the cron path and skips an unchanged file;
- `site_push.py videos` backfills `~/rsarmy-videos`.

Videos stream with HTTP Range.
**Why:**
- **No mount.** A mount ties the pod to host paths, and the cluster can't see `~` anyway.
- **A separate volume.** Video churn and retention never touch the board's SQLite file, and the board's existing 1Gi
  PVC stays unchanged (minikube's hostpath class can't expand).
**Small calls:**
- **The board's key also authorises uploads** (`MEDIA_TOKEN` overrides), so there is no new Secret.
- **Retention keeps the newest videos up to `MEDIA_KEEP_GB`=8.** A scene is about 8 MB a minute (two test councils:
  7.8 and 8.2 MB for 100 s), so 8 GB holds roughly 1,000 scenes. The newest video is always kept. An old one
  backfilled past the budget is deleted again at once and reported as `kept: false`. The hostpath provisioner doesn't
  enforce the 10Gi request (the node has about 630 GB free), so the budget sits under it on purpose.
- **The sidecar goes up before the mp4.** Retention orders by the sidecar's `recording_started`, not the upload time.
- `scripts/spectate-web.sh`'s name guard now accepts `spectate-web-media` beside `spectate-web`.

## 2026-11-28: the site's landing page, history, per-role keys and soft moderation (web-rework, iteration 3)
**Decision:**
- **The landing page.** `/` is the home page, **Now**. The dashboard moves to `/spectate`, and `/` with a dashboard
  query redirects there, so old `/?sel=` and `/?view=map` links still work. The site keeps its own history
  (`history.mjs`): it samples the world and the CRs every minute and stores bounded, downsampled points.
- **Per-role keys** (architect, poster, media) beside the old board key, which still works for everything while the
  callers move.
- **Moderation is soft.** It hides a post, thread or video, logs the change, and never deletes anything.
**Why:**
- The orchestrator asked for the home page as the landing page with old links kept working.
- `/spectate` was free: only `/spectate/*` is proxied to the world.
- The site samples history itself because no host process has to stay up for it.
- The keys accept the old one during the move, so no caller breaks.
**Small calls:**
- **Level-up events are combat levels and total-level multiples of 50.** Every level would flood the feed with 500 bots.
  The levels gained per house are counted in each point instead.
- **Hidden posts stay in `state`, marked.** Dropping them would let a reader's `import` round trip (`board-tidy.py`)
  erase them. Readers filter them for context instead.
- **The 'touch' class comes from `(hover: none) and (pointer: coarse)`.**
- **The service worker only takes navigations and `/site/*`.** It is inert over plain http.
- **The house cape colours fail the categorical-palette check** (purple and blue are about 2 ΔE apart for deutans).
  The lore's colours stay. No chart relies on colour alone: one series per titled card, and the map legend names each house.
- **`site_push.py chronicle` asks the site for the file's sha256** instead of trusting a local stamp. The stamp had
  skipped a fresh site.

## 2026-11-28: house marks, not colour alone; skills read round robin; the delivery log is pushed (web-rework, iteration 4)
**Decision:**
- **A shape for each house, beside its cape colour, everywhere it identifies the house.** The marks are ◆ Altar,
  ■ Charter, ▲ Wardens, ✚ Oath and ● Unbanked, on the site and as the map's dot shapes. On the map this is a webclient
  patch, delivered as a patch file (`overseer/web/webclient-patches/`) for the webclient's `release` branch.
- **Per-skill data comes from reading one player's `/spectate/player` every 2 s, round robin.**
- **The delivery log comes from `works.py sync`, which pushes the Architect's tally and its allocation to the site
  (`live/deliveries`).**
**Why:**
- **The colours.** The orchestrator asked to fix the colour-blind issue while keeping the capes as identity. The
  validator failed the capes as a categorical palette: purple and blue are about 2 ΔE apart for deutans.
- **The patch file.** This agent's worktree can't run git in the shared webclient checkout. The patch was built and
  tested on a copy of `release`'s source (`bun run build`), and the map test shows the shapes.
- **The skill reader.** Reading all 500 players every minute would be 8 requests a second. One every 2 s is about the
  load of one open profile page. Gains are counted per player between two reads of the same player, so they don't
  depend on how much of the army has been read.
- **The delivery log.** The tally lives on a swarm pod's volume, and `works.py sync` already reads it. It does the same
  replay that sets each Work's status, so the site's log and the paid % always agree.
**Small calls:**
- **Skill events** are a multiple of 10, or any level from 70.
- **A Work's ETA** is its paid % over the last 24 h of history, else since its first delivery. An aspect's ETA is its
  own deliveries over 3 days.
- **The admin page is read-only for everyone.** It shows key roles and counts, never keys. Unhiding needs the key.
- **The nav.** Twelve tabs fit at 1280 px: the live status text gives way (an ellipsis) first. Below 1200 px the tabs
  scroll, with a fading edge and a › cue.

## 2026-11-28: per-bot history, a provisional season score, plan diffs, "who carries" (web-rework, iteration 5)
**Decision:**
- **A history per bot.** The skill reader's reads keep each bot's history in `players.json` beside `history.json`:
  total xp hourly for 7 days, each skill's xp daily for 30 days, its last 20 incidents (from its Bot CR), and what it
  carried at its last read.
- **A provisional Season page** scores each house from data the site already has.
- **The plan diff.** The site keeps each house's previous steward plan to show what changed.
- **"Who carries".** The dashboard filters by a toll item, from those reads.
**Why:**
- The orchestrator approved items 1–4 of the proposal.
- Every source is something already pushed or read: the CRs, the skill reader, the delivery log, and the steward
  records. So nothing breaks when the host jobs move into the cluster (branch `in-cluster-jobs`).
**Small calls:**
- **Volume is ranked per member.** The Charter's 239 bots would otherwise win it by size.
- **A house with 0 in a "more is better" metric scores 0 for it**, even tied. Ties otherwise share the better place.
- **The previous steward plan is kept only when `at` changes.** steward.py re-pushes the same plan after posting.
- **Item keys are letters and digits only**, so the content name `bodyrune` and the display name `Body rune` match.
- **The asks graph puts the house glyph (◆ ■ ▲ ✚ ●) beside each name, in its colour**, so it doesn't rely on colour alone.

## 2026-11-28: The host jobs run in the cluster: ops CronJobs + a recorder Deployment (reverses "Scene recorder runs on the host")
**Decision:** the host crontab's jobs and the scene recorder move into the `rsarmy` cluster (`infra/k8s/ops/`,
`scripts/ops.sh`, docs/K8S.md "Ops jobs"). The user, 2026-11-28: "The systems should be installed in minikube, not on
the local machine".
- **One small image, `rsarmy/ops`** (debian slim, python3 + pyyaml, the host's kubectl, a clean `git archive` of the
  files the tools read: bots/tools, bots/data, architect.rs's item table, docs/, scripts/, infra/k8s/). CronJobs
  `works-sync` (:02 past each ten), `steward` (:07), `site-chronicle` (:04), `board-poster` (suspended).
  `concurrencyPolicy: Forbid` replaces flock (the scripts keep their flock for host runs).
- **`kubectl --context rsarmy` works unchanged in a pod.** The image's `/etc/rsarmy/kubeconfig` names its one context
  `rsarmy` (the in-cluster API server, the pod's ServiceAccount token). No tool learned an "in-cluster" mode, and the
  guard hook's rule still reads true on the host.
- **Paths by HOME, not new flags.** Pods run as uid 1000 with `HOME=/home/ops`; the PVC `ops-state` is
  `~/.local/state/rsarmy` and the Secret `ops-keys` (the host's `~/.config/rsarmy/*`) is `~/.config/rsarmy`. URLs
  already had env overrides (`BOARD_URL`, `SITE_URL`): the Service `spectate-web.rsarmy.svc:8899`. New env overrides,
  defaults kept: `RSARMY_VIDEOS`, `RECORD_PRUNE`, `RSARMY_CHRONICLE`, `RSARMY_CLAUDE`.
- **RBAC `ops`:** bots get/list/watch/patch, works + factions read, works/status patch, pods get/list, and pods/exec
  only on `swarm-0`, `swarm-rc-0`, `swarm-wood-0`. RBAC can't tell `swarm.sh ctl` (read) from `ctl '{…}'` (write).
- **The recorder is a Deployment** (`rsarmy/recorder` = ops + Playwright 1.65.2 + chromium-headless-shell + Debian
  ffmpeg). Videos go to an emptyDir, are uploaded to the site's Scenes page (the spectate-web-media PVC) and pruned
  (`RECORD_PRUNE=1`). That upload path is what removes the hostPath problem the old ADR rested on.
- **The chronicle's source of truth is the site's copy.** `site_push.py chronicle` now merges: it adds the site's
  chapters its file lacks (by id) before any PUT, so neither writer (council.py on the host, the CronJob's PVC copy) can
  drop the other's chapters. The repo's `bots/data/chronicle.jsonl` only seeds a fresh `$RSARMY_CHRONICLE`.
**Small calls:**
- **The steward CronJob is a dry run**, like the host line it replaces (`scripts/steward-run.sh` with no args). `--apply`
  writes deliver/reserve keys into the swarm pods and posts; turning it on is the orchestrator's call.
- **board-poster stays on the host for now.** Its "key" is the host's Claude Code login (`claude -p` reads
  `~/.claude/.credentials.json`, an OAuth token that rotates when refreshed). A copy in a Secret would go stale, and a pod
  that refreshed it could log the host out. The CronJob waits, suspended, for a long-lived token from
  `claude setup-token` in the Secret `ops-llm` (`scripts/ops.sh llm-secret`) and the `rsarmy/ops-llm` image (ops plus
  the host's claude binary, ~400 MB, so not in every ops pod).
- **Schedules are offset** from the host lines, so the two never race during the hand-over. Works' stage posts are
  booked in Work `.status.stagesPosted`, which every runner shares.
**Reverse:** `kubectl --context rsarmy -n rsarmy delete -k infra/k8s/ops`, restore `infra/systemd/rsarmy-recorder.service`
from git history, and put back the host crontab lines as they were on 2026-11-28:
```
*/30 * * * * cd ~/rsarmy && PATH=/usr/local/bin:/usr/bin:/bin:~/.local/bin /usr/bin/flock -n ~/.local/state/rsarmy/board-poster.lock /usr/bin/python3 bots/tools/board-poster.py >> ~/.local/state/rsarmy/board-poster.log 2>&1
*/10 * * * * cd ~/rsarmy && PATH=/usr/local/bin:/usr/bin:/bin:~/.local/bin scripts/works-sync.sh >> ~/.local/state/rsarmy/works-sync.log 2>&1
5-59/10 * * * * cd ~/rsarmy && PATH=/usr/local/bin:/usr/bin:/bin:~/.local/bin /usr/bin/flock -n ~/.local/state/rsarmy/steward.lock scripts/steward-run.sh >> ~/.local/state/rsarmy/steward.log 2>&1
*/10 * * * * cd ~/rsarmy && /usr/bin/python3 bots/tools/site_push.py chronicle >> ~/.local/state/rsarmy/site-push.log 2>&1
```
The state the host left behind stays in `~/.local/state/rsarmy`; the PVC copy has moved on from it.

## 2026-11-28: the site gzips, revalidates and sends player deltas; a desk page, house pages, search, a trade-flow chart (web-rework, iteration 6)
**Decision:**
- **gzip, ETags and player deltas.** Every JSON answer and the static text is gzipped. Static files carry ETags. The
  online players go out as deltas from one shared poll (`/api/players?since=`).
- **One pane on a phone.** The dashboard shows a single game pane on a phone until asked for four.
- **New pages and search.** Added `/architect` (the Architect's desk and a trade-flow chart), `/houses/<id>`, and
  site-wide search (Ctrl/Cmd K).
**Why:** the orchestrator asked for these and for measured numbers. On a 390-px phone over 30 s:
- `/spectate` went from 9.9 MB to 4.3 MB. Its JSON went from 2.4 MB to 0.24 MB.
- The Now page went from 0.93 MB to 0.15 MB.
- What `/spectate` still transfers is the game client's own cache (3.9 MB for one pane). It is binary and already compressed.
**Small calls:**
- **gzip is synchronous, level 6, and reuses the last result per URL.** Serving went from 3 ms to 2–5 ms once cached.
  The first gzip of a 190 KB list costs about 10 ms.
- **The player poll stops 30 s after the last viewer.** Deltas are diffed against the last 12 versions (30 s); an
  older `since` gets the full list.
- **The trade flow sizes ribbons by "share of each toll aspect filled" by default.** Item counts would make 1 runite
  bar invisible next to 50,000 arrow shafts. The items view is one click away.
- **Search indexes in the browser.** There is no server index: about 600 entries load on first open.

## 2026-11-29: Season 1 requirements tracker; held keystones re-picked, stretches above all stock; loot is the pen house's, the Mule delivers direct (branch `requirements`)
**Decision:**
- **One table of every requirement.** `bots/tools/requirements.py` lists a row for every toll aspect: delivered/qty,
  house stock, status, owner, next step. It also lists a row for every feature build: exit criterion, branches and last
  commit, test world, merged into `release`, owner. It writes docs/factions/REQUIREMENTS.md (`--md`) and pushes
  `live/requirements.json` to the site after each works-sync run. Owners and blockers are hand-edited in
  `infra/k8s/army/requirements.yaml`, which is not a Kubernetes object. A row with neither prints as **UNOWNED**: 21 of
  40 on the first run.
- **Keystones re-picked** against status.bank and the saves:
  - law runes ×5 → 1 law talisman;
  - cosmic runes ×5 → 1 cosmic talisman;
  - chaos talisman → 1 water orb.
- **A stretch is sized on top of all houses' stock** (new aspect field `stock`, `works.py size`):
  - mithril ore → 2,500;
  - fire runes → 18,000;
  - water runes → 15,000;
  - earth runes → 5,000.
- **Steward:**
  - a pen's loot is the pen house's (current, former and remembered loot runners);
  - the Mule is a direct giver to the Architect;
  - a Smith's own bars over XP_RESERVE plus a pack are collectable, delivered direct to the Architect like the Mule's;
  - the `fleet.qm.bars` aggregate is no longer double-counted.
**Why:** the user asked "can you make sure we are working towards all of the requirements", and the rule for a keystone is
"one rune bar or one rune ore" (rare, and held by nobody). The tolls agent checked packs only. Banks held 25 chaos
talismans, 2,538 law and 1,534 cosmic runes, and 15k fire runes, mostly drops banked by the loot runners. The body runes
never moved because the Altar steward mines essence: 16 Talc → Ned Sunstone hand-overs were abandoned with "not now:
region Mine".
**Small calls:**
- A keystone's credit needs an account of the owning house to hand it in, so a talisman got by the Oath or the Charter is
  an ask, handed over to an Altar account.
- The water orb is the Altar's first Magic gate (Magic 1 → 56) and trains on its own runes, towards Tele Other 74.
- A former loot runner that became a Carrier stays working stock (the bar-ferry rule wins over the loot rule).
- In the cluster the build rows read a committed git snapshot (`bots/data/requirements-builds.json`). The ops image has no
  sub-repos, so `--md` on the host refreshes the snapshot.
**Not done (Rust, other agents' files):**
- architect.rs `ITEMS` needs `("law_talisman", 1458, false)`, `("cosmic_talisman", 1454, true)` and
  `("water_orb", 571, true)` before works.yaml is applied. The architect test fails until then.
- The Quartermaster toll pile for the rest of the steel (STEWARDS.md) is proposed, not built.
**Reverse:** revert the branch's commits. Live Works still carry the old aspects until works.yaml is applied.

## 2026-11-30: work efficiently: WIP limit 2, one topic per session, cheap typed agents, script-first triage (supersedes the 2026-11-26 triage-sprint cadence)
- Why: the 11-14..11-29 transcript review found ~67M output tokens but ~19B cache reads. One session ran 3,784 turns, read
  2B cache tokens and spawned 549 subagents (238 watchdog, 149 debug). Opus general-purpose owners read ~110M cache tokens
  each, and forks read 5B in the quest session. 106 branches merged, yet 0/5 builds were released and no keystones
  landed, because 11 workstreams ran at once. 54 GB of merged worktrees were left behind. The user approved every rule.
- What: CLAUDE.md "Working efficiently". `bots/tools/triage-gate.py` runs every 30 min without a model, and only
  NEW/GROWING clusters (4 h memory) wake the watchdog. One debug agent per root cause, at most 2 at once.
  `.claude/hooks/guard-agent.py` denies forks, Fable and untyped agents with no model, and asks before Opus. The quester
  moves from opus to sonnet. checkpoint step 6 removes worktrees at merge and ends the session. The fleet and rc-army
  skills are split into a core plus references, and old ADRs are archived to docs/decisions/.
- Reverse: revert the commits. The old loop is in git history (triage skill, 2026-11-26).

## 2026-11-29: The N-altar rune line: one generic solo crafter per altar, talismans from a new pen and the steward (branch `rune-line`, W1)
**Context:** the Abyss Work asks the Ninth Altar for 18,000 fire, 5,000 earth and 15,000 water runes (stretch). The RC
army was a two-way air/body switch (`site::set(bool)`), crafter2.rs a second copy (audit F14).
**Decision:**
- `site::ALL` holds every altar (air, body, nature, fire, earth, water) with its level, xp and rune multiplier as data; the
  three new temples get `Region` boxes (they read as Surface). Runelord's `"rune"` flag picks a routed site by name.
- `altar.rs` (`Job::Altar`, control `"altars": {account: site}`): one crafter, solo from its own bank (audit M1), trains on
  air below the level or without the talisman. Crafter 2 now uses its Stats, travel helpers and the Edgeville notes desk.
- Talismans are one a crafter and never used up. Measured in the saves (1,588 accounts): **0 fire, 0 water, 172 earth**
  (the Steels' banks). No Steel pen's npc drops fire or water, so a `wizards` pen (bearded dark wizards, 2/128 each, cap 2)
  was added. steward.py `talisman_moves` hands one over by a raw handover; the talismans show in Bot status.bank.
- "Altar" is a steward direct giver, like the Mule: the steward Ned Sunstone mines essence and never received a hand-over.
**Small calls:** banks Al Kharid (fire), Varrock east (earth), Draynor (water), the nearest by webwalk with risk 0/0/120;
crafter_spot for the new temples is the ruins' landing tile (live: 48/42/73 ticks bank → temple, +0, on tw-slayer);
the wizards pen is gated like the giants (hp 40, attack 25).
**Not done:** desks and ferries for the new altars (one crafter each is enough for the stretches); Runelord's other
`ptr::eq(&BODY)` checks are its air↔body route legs and stay. Who crafts (Quartz off crafter 2's air line, or trainees)
is the user's call.
**Reverse:** clear `"altars"`; revert the branch.

## 2026-12-01: Runelord's 7-tick cycle (blind craft), dispatch paced by the ideal cycle, plants in a free tick (branch `runelord-ticks`)
**Context:** the user wants tick-perfect records, slowed only by random events. Runelord ran at xph60 ~122k. That was 80% of
the 8-tick ceiling (151.9k = 6000/8 × 27 × 7.5), not the "153.7k, at its ceiling" in XPH.md, which used 28 essence. Only 53% of
cycles were the ideal 8 ticks. Every lost tick was in "open", where the partner arrived late. The trade itself was exact.
**Decision:**
- **Dispatch C is never slower than the ideal cycle** (`dispatch::c()`). The beat released one ferry per *measured* gap,
  so arrivals came one per gap. That is a fixed point at any C, and it held at 5.4–6.0 s for hours. Over-supply only queues a
  ferry in the altar. `on_the_way` only counts ferries within 150 tiles of the bank: five loaded ferries stranded at Yanille
  re-registered on every re-plan.
- **Blind craft:** the altar OPLOC rides the crafter's confirm. If it is read after the confirm that completes the trade, the
  craft runs in the same tick, so the cycle goes from 8 to 7 (173.6k ceiling). The click closes any open modal and would
  decline an unfinished trade, so it goes out only when the confirm screen shows on the frame right after our blind
  accept (proof that the giver is read first). A miss turns it off for 10 min. Status: `main.trades.blind_ok/blind_fail`.
  This is plain client input, not a content change.
- **Strange plant** (npc timer 45, hostile at 90): picked on the frame the crafter's trade request would go out, once 46
  ticks old (it costs 1 tick). Before, a plan stood him beside it until it ripened (31 s without a trade). The fruit is dropped in
  the next request's batch, ahead of the op (a drop's clearPendingAction after it would cancel the request).
- **Body ferry cap 35 → 45** (MAX_BANK_FERRIES 45): 7 ticks needs 23.1k essence/h. With the 8-tick pace only ~2 loaded ferries
  waited at the bank.
**Gotcha:** PLAYER_INFO (the frame counter) can be read before that tick's stat and inventory updates. A landed blind craft
was first called a miss, and the desk then waited 12 s.
**Not done:** the five ferries stranded west of White Wolf Mountain that pickpocket Yanille men for their boat fares. They are
fare/recovery work and not Runelord's loop; the cap covers them.
**Reverse:** revert the branch's commits (the blind craft is the `c.blindcraft` block in `desk_tick` plus `blind_craft_frame`; with it gone, set `IDEAL_CYCLE` back to 8).

## 2026-12-04: Farming and Slayer released to world-0 (first two of five builds); Tele Other held back
**Decision (user):** "Lets release farming and slayer!" Both Works were Paid 100%. Asked whether Tele Other should ride along
(it sits on the shared `stats-18-19` content branch), the user chose **keep it out**: not earned yet.
- `release` = release + stats-18-19 + farming + slayer in all three sub-repos (engine 4944c588, content f3fe5675f,
  webclient 0fc5483). Tele Other and the tablets are reverted **on content `release` only** (three reverts + f3fe5675f, which
  frees interface ids 10984-11021 and varp 359). `rsarmy` (integration) keeps Tele Other: a49029842 re-adds it after
  merging `release`. To unlock Tele Other later, cherry-pick that restore commit onto `release`.
- **Ids:** Farming and Slayer had both imported at the same next free ids (31 models, 7 objs, 3 npcs, 1 seq, 1 animset).
  Farming merged first and kept its ids; Slayer's moved with `cache_import.py rebase-ids` / `resolve-merge` (objs 4293-4299,
  npcs 1381-1383). The old `slayer` content/root branches still carry the old ids: use `slayer-rel`, or main.
- **Proof before deploy:** a combined test world (tw-slayer from the candidate): statstest, slayertest and one
  `farmingrun --kit --trees` run PASS, before and after removing Tele Other.
- **Bots:** the roles are on main and deployed, off by default: control `slayer` (N or names; d144f1ae) and
  `fleet.farming` (bb32d85b). `slayer: 2` set on swarm 2026-12-05 (Bo Steel, Ada Steel). Farming is not switched on: the key
  moves every Woodcutter at once and the lost-axe bug (farming.md) is open.
**Gotchas:** (1) a content release changes the cache CRCs, and the armies read `/crc` only at process start: every login
failed with code 6 for ~10 min until the armies were redeployed (now in skill `rsarmy-deploy`). (2) `gen-webwalk.sh` reads
the local pack: `npm run clean && npm run build` in server/engine first. (3) `farmingrun` without `--kit` fills the
inventory at setup and fails at the first shop; that is the harness, not the content.
**Tick:** 158 ms mean at 265 players right after the restart, 253 ms at 516; 490 ms mean just after the role deploy (re-measure).
**Not done:** the Works still read Paid: `release.py unlock` (recruits, muster scene, phase Unlocked; RELEASE.md) is not
built, so requirements.py shows 0/5 released. Farming live run with the key on. The 19 merged root worktrees.
**Reverse:** in each sub-repo reset `release` to the pins before c45ab891 (engine 4da6c7ca, content 43287675, webclient
01bbe56c), `/rsarmy-deploy`, regenerate webwalk, redeploy the armies; set `slayer: 0`.

## 2026-12-16: Iron for Smithing xp while the Quartermaster holds an iron surplus (reverses "stop iron platebodies for xp", doc 11 Q4)
**Decision (agent, within the owner's brief):** iron is worth smelting and smithing when it is in surplus and coal is the limit.
The 2026-11-25 rule (docs/toolkit/11-fleet-progression.md Q4: no iron for xp) was made when iron was short and 45,123 iron
platebodies had piled up unused. Now the Quartermaster holds ~141k iron-ore notes (`IRON_SURPLUS` 30,000: Rimmington already drops
its ore over it, backlog 50) plus ~14.5k iron bars, ~362k Smithing xp unsmithed, while coal (~2.5k/h, all consumed) gates the
steel/mithril/adamant bars and 11 of 12 Smiths were 15-100% idle.
- **Gate:** `fleet::iron_in_surplus` = Quartermaster iron notes > `IRON_SURPLUS`. Under it nothing changes from before.
- **Furnace Smiths:** `qm_smelt_load` lets plain iron past `FURNACE_IRON_CAP` (400) up to `FURNACE_IRON_CAP_SURPLUS` (2,000) bars
  banked, in loads of 56 ore (`SURPLUS_IRON_LOAD`), so the Smith is back at the desk soon. Coal work first: `pick_recipe` only falls
  to plain iron when no steel/mithril/adamant pack is full, and the ore is dealt as before.
- **Xp lead:** `stock::pick_iron` falls back to the iron platebody (5 bars, the same xp per bar for every piece) only when
  `xp_piece` finds no steel/mithril/adamant piece (none over its `XP_RESERVE`, or none in hand). The bar run (`anvil_short`) and the
  88s' hand-back (`handback_bar`) add iron last to the lead's xp list (`stock::xp_bars_iron`) and only while the lead holds under
  `IRON_GAP` (10) bars of the others. The bars ride the existing bar_note / courier / bar_anvil desks (bar-agnostic).
- **The pieces:** like the steel xp pieces, they stay in the Smith's bank. `STOCK` has no iron piece, so `wanted` is false and the
  courier never carries them: no extra courier load (backlog 27: uncollected armour parks anvil Smiths). Dropping and alching are
  not available. The bank slot stacks them (one slot).
**Not done / owner:** all-steel `BAR_MIX` (+24% xp per coal; stalls mithril and adamant gear), the scorpion-side guild rocks,
more accounts to shorten rock respawn. **Reverse:** `iron_in_surplus` -> false (or raise `IRON_SURPLUS`); the code is otherwise dormant.

## 2026-12-16: Idle 88s to the furnace (a Smith's role flips once; BACKLOG 55)
**Decision (agent, within the owner's brief "a use for idle Smiths"):** three of the four level-88 anvil Smiths become furnace Smiths and smelt
iron (`fleet::flip_idle_tops`, `TOPS_TO_FURNACE` 3, one 88 stays at the anvils, only while `iron_in_surplus`). Why: the 88s earn 0 xp (`xp_lead` and
`iron_second` skip the stock's top level, `stock::top_level()`, "nothing more to gain": true of stock pieces, not of xp) and sit 72-79% "thinking", while the
short input to Smithing xp is iron bars (stock 14.5k -> 0.5k, flat for 4 h while Hal eats about 1,280 bars/h), not anvil time and not ore (125k notes).
A bar costs 8 furnace ticks (smelting.rs2: 4 ticks a try, `randominc(1)` fails half) and the furnace Smiths already smelt ~42% of their time, so only more smelters add bars,
with no coal. Rejected (numbers in BACKLOG 55): the 88s smithing iron or a 3rd `iron_second` (+0: same bars), another job (coal, mithril and adamantite rocks all owned; fishing is a skill
nobody is short of).
**Reverses nothing the owner said.** The owner's rule (2026-11-22) is "a smith should either be a furnace or anvil variant, never both": a Smith still has one role at a
time. "A set role is never flipped (a flip is a 240-tile walk)" in `assign_smith_roles` is the agent's own rationale from e11c9702, not a quote; the flip is a deliberate,
one-time exception for Smiths that have nothing left at the anvil, and it does not reverse the iron-for-xp ADR (2026-12-16): the surplus gate is the same one, and a lower
ore stock turns the flipped Smiths back to coal work only (they take coal packs first like the six).
**Not done / owner:** all-steel `BAR_MIX` (+24% xp per coal), the scorpion-side guild rocks, a second furnace nearer a bank (Falador bank-furnace is 38 ticks a leg of a ~220-tick
iron round trip; Edgeville or Al Kharid would save ~20%, new routes, untested). **Reverse:** `TOPS_TO_FURNACE` = 0 stops new flips; the three flipped Smiths keep their furnace role
in `rcarmy-roster.json` (set `anvil` back to true there by hand, or let them be: they are cheap smelters).
**Outcome (2026-12-16 18:40Z): NO-GO, reverted.** The flip (82200e86) did not raise total Smithing xp/h (102.9k -> 100.9k, -2.0%; the lead +7%, Hal 31.4k -> 14.6k, bars
reaching the anvils -29%), so by the go/no-go set before shipping (>= +10%) it goes back: `restore_flipped_tops` returns the three to the anvils; `flip_idle_tops` is deleted. The
step-1 reasoning (iron bars, not anvil time, are the short input) stands, but "more smelters make more bars at the anvils" did not hold: the bar keeper (one furnace Smith a bar
type, `bar_keeper_for`) and the small runs it carries are the likelier limit. BACKLOG 55 has the numbers. No owner decision is overridden by either the flip or the revert.

## 2026-12-16: Steel stops 3,000 ahead of the lead (what limits bars reaching the anvils; BACKLOG 56)
**Decision (agent, within the standing brief "more Smithing xp from the chain"):** `pick_recipe` takes no steel pack while the fleet's steel (`bar_counts`) is more than
`STEEL_AHEAD` (3,000) over what the xp lead may smith (`stock::xp_keep`: XP_RESERVE 4,000 + the toll reserve). Iron fills the furnace time instead; mithril and adamant still go by the 4:1:1 mix; a book order's steel
still smelts (`wanted` bypasses `pick_recipe`). Counters first: `barflow.rs` and a `DIAG bar flow` line every 10 min (f21a9526).
**Why (numbers in BACKLOG 56):** the revert of the 88s' flip did not bring Hal Weaver back (31k -> 0-3k xp/h) because the cause was not the flip. Since coal rose (pooled guild rocks, d030f3f3) a steel pack is always
full at the QM desk, `pick_recipe` prefers it to iron, and the six smelters made 1,344 steel/h for ~1,080/h smithed, so steel piled up (+1.2k/h, 8.1k) while iron smelting fell from ~1,100/h to 50-200/h. The
transport (keeper, `bar_note`, courier) was not the limit: 7-33 iron bars sat on the furnace side, `bar_note` iron = smelted iron. The earlier ADR's guess (keeper runs of 15-16) was a symptom of few bars, not the cause.
**How the earlier trial reads now (not a reversal):** the 82200e86 flip ran in the steel crowd-out period; the three 88s took coal packs first like the six, so extra smelter time went to excess steel too. "More smelters" was
not disproved; it was measured under a condition (steel unbounded) that wastes the added time. Flipping again is a separate step after this one, and stays the owner's "furnace or anvil, never both" territory (a flip is not walked back).
**Not decided / owner:** all-steel `BAR_MIX`; flipping the idle 88s again (+67% smelter time, option (c)); Al Kharid smelters (+19% per smelter, ore/coal plumbing; not worth it). **Reverse:** `STEEL_AHEAD` = `u32::MAX`.
**Outcome (2026-12-16 21:10Z): GO, kept.** First deploy (081354f4) held back nothing: the cap read the Smiths' packs and banks (6.2k) and missed 2.2k of steel in the couriers' packs; 7a91d915 counts them. 60 min before (18:58-19:58) vs 60 min from +10 min (20:09-21:09):
total Smithing xp/h 74.4k -> 93.3k (+25%), lead 42.5k -> 49.7k, Hal 3.2k -> 23.8k, six furnace Smiths 25.8k -> 18.7k; iron smelted ~100-200 -> ~1,000/h, steel ~1,300 -> ~0; no bar stock drains faster; no timeouts added (BACKLOG 56). Pre-trial 102.8k is not reached
and the hour is partly a burn-down of surplus steel: when steel resumes at the lead's use the steady state is expected near 85-90k (not yet measured). The per-hop counters stay. Open: a second bar-run slot, and more smelter time (the idle 88s).

## 2026-12-16: The idle 88s smelt again, steel capped: NO-GO, reverted by name (BACKLOG 55/56 retest)
**Decision (agent):** the flip (bffdd596: Cora Miller, Nia Fisher, Zed Cooper to the Falador furnace once, Zed Sawyer stays at the anvils) ran 2.5 h with the steel cap (STEEL_AHEAD) in place. It failed the go rule set before shipping, so b4a7c944 sends the three back to the anvils: `restore_flipped_tops` now lists
them by name (`FLIPPED_88S`), `flip_idle_tops` is deleted, so the flip and the restore cannot ping-pong. The rule "furnace or anvil, never both" held throughout (one flip, one flip back, no Smith did both at once). This does not reverse the steel-cap ADR; it answers its open lever (c).
**Why (numbers in BACKLOG 55/56 retest):** smelted bars went 1,217 -> 2,060-2,215/h (smelter time was the limit and the nine smelters are full), total Smithing xp/h +13% and +16%, but all of it is smelting xp: the extra furnace time went to steel once the cap released (steel 22 -> ~1,000/h), coal ran out (min 6),
iron to the anvils stayed ~750-825/h and the anvil Smiths' xp fell (Bo + Hal 70.3k -> 64.8k / 68.5k). Hal's 19-21k is not an iron-supply limit any more (iron bars piled up, 432 -> 917); his own hand-over of wares looks like the next limit (unproven). Hour 1 also dropped the lead 10% at the steel hand-off.
**Two corrections to earlier ADRs:** (1) "Hal needs more iron" held only while steel was uncapped; with the cap, iron to the anvils was ~750/h and Hal still sat at 20k. (2) The steady-state estimate (85-90k total) was right for the six smelters (baseline hour 89.6k); the flip adds smelting xp on top, not Hal's xp.
**Owner decisions:** (a) does smelting xp alone count as a win? The flip would be +12-15k xp/h of the Smithing hiscore at the price of coal at ~0 and no gain at the anvils. If yes, one line re-applies it (bffdd596 is the commit; restore the roster by hand or re-add the flip). (b) The next lever is not smelters: Hal's ware hand-over and coal (more coal -> more steel is the only
use of the added furnace time). **Not verified:** the cause of Hal's drop, a second bar-run slot, a clean third hour. **Reverse:** `git revert b4a7c944` re-applies the flip.


## 2026-12-17: The idle 88s smelt again: the coordinator's decision (re-applies bffdd596; BACKLOG 55/56 retest)
**Decision (coordinator, not the agent's):** re-apply the flip of the three idle level-88 anvil Smiths (Cora Miller, Nia Fisher, Zed Cooper, by name, Zed Sawyer stays) to the Falador furnace (`git revert b4a7c944`). The retest's second hour gave total Smithing 104.2k vs the 89.6k baseline (+16%, 101.6k in hour 1) with the lead at +0.4% (Bo 49.4k vs 49.2k), from three bots that otherwise make 0 xp. The go rule's clause "QM coal not at 0" was a poor criterion: coal at ~0 was also seen after the revert, and it only means the coal is being used. That reverses the NO-GO of the previous ADR on that criterion only; the other misses are real and are tracked as the next limit (BACKLOG 57).
**Kept so a later revert still works:** `restore_flipped_tops` and `FLIPPED_88S` (the three names) stay in the code, and `rebalance` runs the restore instead of the flip when `TOPS_TO_FURNACE` is 0. So the way back is one constant (`TOPS_TO_FURNACE` = 0, redeploy); the flip and the restore never both run, so they cannot ping-pong. Every furnace Smith that is not on the list (at 88 or not) is left alone. "Furnace or anvil, never both" still holds: one flip, a Smith has one role at a time.
**Guard (set before shipping):** over the 60 min starting 20 min after the deploy, revert again (`TOPS_TO_FURNACE` = 0) if the lead (Bo Smith) is more than 5% under 49k xp/h or total Smithing (index 5 of `xp` in the snapshot rows) is under 95k xp/h. **Owner:** the "does smelting xp alone count" question of the previous ADR is answered by the coordinator: yes.
**Outcome (2026-12-17 ~01:40Z): guard FAILED, reverted (`TOPS_TO_FURNACE` = 0; `restore_flipped_tops` sends the three back by name).** Deployed e132a68a at 00:24:37Z; over 00:44-01:35Z total Smithing was ~53k xp/h (guard: >= 95k) and Bo Smith 18.6k (guard: >= 46.5k); Hal Weaver 0.9k (flat from 00:43Z, no bars in his pack). Not a gradual drift: it broke ~00:41Z while nine smelters made 1,300-1,980 iron/h and
steel stopped (cap), but the bar runs carried 16-47 iron notes each (the nine keepers' stacks are small: 13-47 notes at 3-min runs; furnace-side iron 100-240 sat in nine banks), so the iron bars reached neither Hal nor Bo (Bo smithed iron too once the steel over its reserve was spent). The flip's gain (smelting xp) was real and the anvils' loss larger. The cause is the bar-run slot (BACKLOG 57 / ADR "A second bar run"), not the flip as such; the coordinator may re-apply the flip once the transport is fixed (one constant: `TOPS_TO_FURNACE` = 3). Counters (`bar runs` in the DIAG line) shipped in 5f49b292 show the slot: 3 slot waits in a window, 1,035 s waited in total.

## 2026-12-17: A second bar run (the bar-run slot is the next limit; BACKLOG 57)
**Decision (agent, within the standing brief "more Smithing xp from the chain"):** up to two bar runs out at once (`courier::BAR_RUNS` 2) instead of one. Why (numbers in BACKLOG 57): the 88s' re-applied flip (reverted by its guard at 01:31Z) made nine smelters turn out 1,300-1,980 iron/h but one run slot (~3 min a run, one keeper's stack of 12-108 notes, six of 18 runs a thin adamant run)
moves ~670 iron/h, Hal Weaver's xp is 25 x the bars delivered to him (21.1k at 846 bars, 19.0k at 724), and iron piles at the furnace (100 -> 730). The first hypothesis (Hal's finished wares blocked by courier pack room) was measured and refuted: iron platebodies are banked, never couriered; the book wares he holds
cost ~12 min of 24 h. **Rules unchanged:** the owner's "furnace or anvil, never both"; what the Smiths do with loot and gear; iron platebodies stay in the bank (2026-12-16 "Iron for Smithing xp"). **Only what moves:** which courier may start a run, and a DIAG part that measures it.
**Second-run rule:** a second courier registers only for a bar the furnace side can fill now (BAR_MIN at its keeper) that is not already out, or the same bar with two keepers holding BAR_MIN of it; never a third run, never with fewer than three couriers (one stays at the anvils). **Reverse:** `BAR_RUNS` = 1.
**Tested at six smelters** (the flip is off), where iron smelted ~ iron delivered and the second slot can add only what is smelted: expected NO-GO by the Hal +25% rule (the before hour already had Hal at 27.5k, +25% would be 34k, above his ~32k ceiling); shipped to measure no harm and so a future flip has a transport. **Go/no-go (before shipping):** Hal up >= 25%, the lead (Bo) within 5%, total Smithing not lower, over 60 min after a 10 min settle against the 60 min before. See BACKLOG 57 for the expected numbers.
**Outcome (2026-12-17 03:56Z): NO-GO by the rule, reverted (`BAR_RUNS` 1; counters stay).** 60 min before (01:42-02:42Z) vs 60 min from +10 min (02:55-03:55Z): total Smithing 87.2k -> 84.4k, lead 38.4k -> 49.2k, Hal 27.5k -> 7.2k. The second slot ran and did no harm (the lead +28%, no timeouts), but the before hour was the steel-capped transient and iron smelting fell to 60-480/h when steel resumed, so there were no iron bars for any run (furnace side 7-62). The limit at six smelters is furnace time shared with steel, not the bar run. The block the slot removes exists only with more smelters (the failed flip hour).
**Owner/coordinator decision needed:** the flip (`TOPS_TO_FURNACE` 3) together with `BAR_RUNS` 2 is the combination the evidence points at, untested; or iron ahead of steel in `pick_recipe` at six smelters (Hal ~25k instead of ~7k, the lead's steel burn-down in ~1-2 h more, see ADR 2026-12-16 "Steel stops 3,000 ahead").
