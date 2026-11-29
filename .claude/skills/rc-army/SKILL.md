---
name: rc-army
description: Run, monitor, tune and debug the runecrafting bot army (bots/crates/swarm, binary rcarmy). One Crafter (Runelord) crafts runes at an altar (body runes since 2026-11-18; the control key rune), and runners, ferries, miners and bank ferries supply him essence by trade, with no cheats. Use it whenever the user asks about the RC army, the bot army, xp/h, Runelord, runners, essence, trades, "how is the army doing", "add more bots", "stop/start the bots", or when a runner is stuck, dead, failing trades or looping. Also use it before changing army code (army.rs, exec.rs, rcarmy.rs) or its routes.
---

# RC army

Design and rationale: docs/DECISIONS.md, "RC army design". Code: `bots/crates/swarm/src/{army,exec,world,net,routes}.rs`,
`bots/crates/swarm/src/bin/rcarmy.rs`. Map data: `bots/data/routes.json` (from `scripts/gen-routes.sh`).

## Where it runs (since 2026-11-19): two pods in the cluster
- **`swarm-rc`** (pod `swarm-rc-0`): the RC group: crafter, runners, ferries, miners, bank ferries, couriers, mule.
- **`swarm`** (pod `swarm-0`): fleet, steels and supply, plus the spectate `feed` sidecar.
- **`swarm-wood`** (pod `swarm-wood-0`, 2026-11-20): the Woodcutters and the knife Cutler (fleet skill).

Each pod has a `keeper` sidecar and a state volume at `/app/.tui`. The roster's desired state is the `Bot` CRDs
(`kubectl --context rsarmy -n rsarmy get bots -l rsarmy.dev/group=rc`), and images are tagged with the git sha
(docs/BOTS.md). The host has no army: `scripts/rcarmy.sh start` refuses while a swarm pod runs, because two processes
would log every account in twice.
```bash
scripts/swarm.sh status                          # per StatefulSet: the sha its pod runs, its template's sha, ready/restarts
SWARM=swarm-rc scripts/swarm.sh logs 200         # the RC army log (the default SWARM is swarm)
SWARM=swarm-rc scripts/swarm.sh state            # rcarmy.json: status, rewritten every second (main xp/h, trades, roster)
SWARM=swarm-rc scripts/swarm.sh ctl              # the control file; ctl '{"runners": 80}' merges JSON into it (polled every 2 s)
scripts/swarm.sh image && SWARM=swarm-rc scripts/swarm.sh deploy   # release main to the RC pod WITHOUT logouts
scripts/swarm.sh recreate                        # template changes (keeper, volumes, args): deletes the pod, every bot relogs
kubectl --context rsarmy -n rsarmy patch bot <name> --type merge -p '{"spec":{"paused":true}}'   # pause one bot
```
**Deploys keep every bot logged in.** Only the target pod's `rcarmy` container restarts on the new image; every other
swarm StatefulSet gets the image in its template only, and takes it when its pod is next recreated (`status` shows the
drift).
- On SIGTERM rcarmy reads its pod. No deletionTimestamp means a deploy, so it snapshots each session at its next quiet
  moment (socket, both ISAAC states, unread frame bytes, the whole `World`) and hands the sockets to the keeper.
- The new container takes them back and resumes.
- A pod deletion logs everyone out. The keeper drops anything nobody collects within 10 min.
- The engine force-logs out a player after 100 ticks without a byte from it (~60–70 s), so the silent gap must stay
  short. `deploy` prints it (1–11 s measured) and any server LOGOUTs (0 since the feed fix).
- Lost on a deploy: in-flight exec plans, trade queues and desk owners, all rebuilt within seconds.
- **Pitfall (2026-11-22): a Shared deadlock looks like a failed hot reload.** `sh.lock().event(format!(.. sh.lock() ..))` (two locks in one statement) hangs every think thread; the liveness restart then kills rcarmy before it hands over, so the next deploy finds the keeper "holding nothing; fresh logins" and the whole pod relogs at the login-gate rate. Snapshot structs are already tolerant (`serde(default)`, world.rs); look for a lock hang (`rcarmy` restarts, silent log) first. Bind first, then lock. `bots/tools/lock-order.py` (run by `cargo test`) flags two `sh.lock()` in one statement since 2026-11-28. Locks are `parking_lot` (no poisoning, F18): a panic under `Shared` kills one bot, not the pod.
  A crash fix goes to **every pod whose running sha contains the bug** (`scripts/swarm.sh status`, `git merge-base --is-ancestor <bug> <sha>`): c313061 shipped to swarm only, and swarm-wood (still on 77dcf4a, which had the bug) crashed and relogged 105 bots 20 min later (2026-11-22).
- **Deploy time (2026-11-19):** about 40 s in all.
  - Image: 16 s, from cargo profile `deploy` (no LTO, incremental, cached target dir). It was 79 s under `release`; a
    cold build is ~120 s.
  - Rollout: ~25 s, mostly the handover waiting for every session's quiet moment (up to ~15 s while trades finish).
  - `deploy` prints both.
  - A "rollout" of ~250 s with a 1-2 s silent gap was the script, not the pod (fixed 2026-11-21): every build is tagged
    :<sha> and :dev, the runtime may report either in `containerStatuses.image`, and the wait matched the name. It
    matches the image ID now; `status` resolves the running sha the same way (a pod showing `dev` was that).
- **Courier mode** (where miners take their notes) is set every second by the status writer. In the crafter's loop
  it defaulted to "no couriers" while he was offline, and sent ~60 miners to Edgeville.

**Login order matters:** the crafter logs in last. The engine reads players in login order, and the 8-tick trade
cycle needs Runelord read after his givers (tick-perfect skill). Deploys keep the order, since no one relogs; a full
relog (recreate) rebuilds it, because the crafter waits for the others. A giver that relogs alone lands after him.

## Crafter 2 and its Feeders (2026-11-26; `swarm/src/crafter2.rs`, docs/toolkit/12-second-crafter.md)
- Control `"crafter2": "<name>"` (Quartz) makes the crafter. Feeders (`Job::Feeder`) are **new accounts**: raise `runners`,
  and each fresh Runner that finishes Rune Mysteries with an air talisman becomes a Feeder while `feeders < feeders_target`.
  On disk both are Miners (a Feeder with site "feeder"); the key and `crafter2::restore` re-apply them.
- The line runs on **air** (Falador east bank, the Air Altar) up to 44. Crafter 2 owns `swarm::desk` "crafter2" on the
  altar's approach tile (order-agnostic: login order doesn't matter). A load is exactly 25 by count: crafter 2 keeps its
  talisman, a banana and its runes, and banks the runes every 5,000.
- **Split**: `feeders_target` = `crafter2_share` (0.5) × (mined − Runelord's use)/h ÷ 680, capped at `crafter2_feeders_max`
  (15). Status `split` (and the CRAFTER2 line every 5 min) shows mined_h, runelord_ess_h, crafter2_ess_h, feeders and
  courier_notes. A Feeder with an empty bank takes one 8,100-note chunk from Ike at the Edgeville miners' desk. It is
  released the moment the notes land. Nobody draws below 1.7M courier notes.
- Pitfalls hit live: the courier re-queued within 3 s and dealt 8,100 six times (f53bc9c); crafting before the desk booked
  the trade read every trade as "closed without the load" (only the tick crafts, once `desk::current` is None; the planner never does). Banana: slot 4.
  **Every hot reload costs Runelord a hole.** Five deploys in 40 min read as xph10 125k / xph60 139k. 12 quiet minutes
    later it was 150.7k at cycle 8.18, with 35 ferries and the courier stock intact. Batch RC deploys.

- **Nature line (2026-11-26, `crafter2::line()`):** at Runecraft 44 with a nature talisman held or banked, crafter 2 moves
  to the Karamja temple (stand (2400,4839), desk `crafter2_nature`). Ardougne south is the bank (boat 30 each way).
  - The first 2 Feeders holding a nature talisman are **Ferries**. Each owns desk `c2ferry0/1` on the portal landing
    (2865,3022), takes a hauler's 25, goes in, and gives them to crafter 2.
  - Every other Feeder **hauls**: 25 essence + one round trip's fare (60; the rest stays banked) from Ardougne to the landing. A
    hauler without a fare waits at the bank (`Wait never`).
  - Crafter 2 banks nature runes at 2,000.
  - Status: `split.line`, `split.ferries`, and the CRAFTER2 line's `line … ferries …`.
- **Cross-pod hand-overs** (`swarm/src/handover.rs`): the same `handover` list goes into BOTH pods' ctl files, e.g.
  `SWARM=swarm-rc scripts/swarm.sh ctl '{"handover":[{"from":"Gus Steel","to":"Quartz","obj":1462,"n":1,"bank":"edgeville"}]}'`
  plus the same call without SWARM. The bank names are chatmarket's `BANK_NAMES`.
  - Log: `HANDOVER <from> → <to> <obj> xN at <bank>: giver|receiver starts`, then `…: done, gave/got …` or `abandoned`
    (20 min; retried after 10).
  - Finished keys persist in `.tui/handover.json`, so leaving the list in place is harmless.
  - The giver starts only at a safe moment: no quest step and no fight target for a Steel.
  - Use it for talismans and coins between any two accounts, same pod or not.
  - Pitfalls hit live (2026-11-26), all fixed in handover.rs:
    - A Steel offered its talisman into the Buyer's supply window. It now acts only in a window with its partner.
    - A full pack can't withdraw. The bulkiest kind goes in first.
    - WithdrawN takes 10 a tick, ~4 min per 1,000 coins. A stack ≥ 100 comes out whole and offer-X gives exactly n.
    - Twelve receivers asking one giver stalled its bank visit. Receivers only answer.
    - pinfo names outlive the view, so pids are taken only from `others.order`.
    - A giver's "gave" once counted any drop. A talisman that went to another Steel read as given. It now needs a
      window with the receiver (else `LOST`).
- **Food (BACKLOG 12, 2026-11-26, f7d9f11):** the line's food comes from a fleet food desk by a **noted** hand-over:
  `{"from":"Ada Chandl","to":"<member>","obj":379,"n":100,"bank":"falador west","noted":true}` in BOTH ctl files. Banks hold
  items unnoted, so `noted` counts bank + pack (both forms), withdraws the stack as notes and offers n notes (key ends
  `:noted`). The food couriers run `handover::tick` from `fleet::think` only at their own booth with no desk work; their
  desk waits meanwhile. List only **online** receivers: the giver serves entries in order and waits up to 20 min on each.
  - Nature line: crafter 2, Ferries and haulers carry FOOD_NATURE (2) and tick-eat (`crafter2::eat_tick`, log
    `CRAFTER2 FOOD ate`); the load is **23** there (`crafter2::load()`; crafter 2 holds talisman, fare, runes, 2 food). No
    food anywhere: wait at the bank (never leave the mainland without it). Air carries none; the old 30-min waiver is gone.
  - Status `split.food_short` (pack + bank < 10), `split.food`, `split.eats`; the CRAFTER2 line shows `food short`.
    New Feeders get their entry from control `food_auto` (below).
  - Crafter 2 takes FOOD_C2_TRIP (4) out of the bank and eats down to 2 in the temple before a load; on Karamja anyone eats
    at base − 6 hp (`EAT_MARGIN`; a spider hits 5).
  - Control `crafter2_line`: `"air"` pins the line on air (status `line_control`), `"auto"` (default) moves to nature at 44.
  - Pitfalls hit live (2026-11-27), fixed: `WithdrawN`'s n is the count to **hold** (the fare top-up "60 − held" took nothing
    and looped bank visits to a livelock); a hauler still walking at the landing declined every Ferry window (62 fails in
    18 min: it stops its walk within `LANDING_R`); a giver's stale resumed bank view read 0 coins and marked three
    hand-overs done unrun ("nothing to give" now needs a bank open in the errand); a bank `Wait never` counted as a
    failure and relogged broke Feeders every 4 min. Coins for broke Feeders: Ula Pumice (48k) gave 1,000 each.
  - A third jungle-spider nest sits on the landing approach (spawns 2844-2853, 3054-3063, reach 11); fleeing a snake there
    pushed Quartz into it and then north into nest 1. Webwalk v14 (efeb8e8) routes south of it.
  - **The Ferry hand-off (2026-11-27, 0ff18dc):** 355 of 355 "closed without the load" at c2ferry0/1 matched 355 hauler
    `cancelling 'travel to 0,2655,3283~1' (trade window open)`. In the frame between the two trade screens (`main_if` None,
    trace `3323 - 3443 -`) the offered 23 read as 0, the planner sent the hauler to the bank, and that step closed the
    confirm screen. The shared tile was not the cause: each desk answers only its own partner. Fix: rcarmy's `trade_recent`
    covers the crafter-2 desk ctl (`qc2.recent(3 s)`), eat_tick waits 1.5 s after a window, and the Ferry desks' radius is
    LANDING_R. **Any new DeskCtl in rcarmy must join `trade_recent`.**
  - Pinned to air while in the nature temple, crafter 2 dropped its nature talisman and food (the Drop kept only the line's
    talisman), then looped on a Drop that kept its coins: 20 min idle (ab0f650 keeps both talismans, coins and off-line food).
    Its talisman came back by hand-over from Fen Steel's bank.
  - **food_auto** (control, both pods): `{"from":"Ada Chandl","obj":379,"n":100,"bank":"falador west","noted":true,
    "peers":["swarm-rc-status:9300"]}`. The RC pod's status `split.food_want` lists online nature-line members under
    FOOD_LOW. Both pods turn each name into the hand-written entry (same key, so nobody is fed twice); swarm-0 reads the
    names from `peers` every 30 s. No more per-Feeder entries.
- **Nature-line pitfalls (2026-11-26):**
  - recovery's "lost on Karamja" shipped Feeders and crafter 2 home, and the 10-min stranded rule retired 4 haulers
    waiting at the landing. Both exempt the line now.
  - **Jungle spiders kill the 10-hp haulers.** Two nests sit on the only rendered routes: (2796-2799, 3104-3116) on the
    Musa/Port Sarim side and (2767-2768, 3204-3210) south of Brimhaven. 8 deaths in the first ~40 min. This blocks
    BACKLOG 9.

## Altar crafters: the N-altar rune line (2026-11-28; `swarm/src/altar.rs`, branch `rune-line`, audit F14)
One generic crafter for any altar in `site::ALL` (air, body, nature, fire, earth, water; a new altar is a `Site` row in
site.rs plus a `Region` box in world.rs). Each works **solo from its own bank** (audit M1: talismans, not essence, are the
limit); desks and ferries for the new altars are not built (crafter 2's line keeps its own).
- **Start one:** `SWARM=swarm-rc scripts/swarm.sh ctl '{"altars": {"<account>": "fire"}}'`. The account becomes
  `Job::Altar` (status job "Altar"); drop it from the map (`{"altars": {}}` empties it) to send it back to mining. Never
  Runelord, the Mule, the Architect, a Courier, a Steel or a fleet account. A name in `altars` beats `crafter2`.
- **Levels:** fire 14, earth 9, water 5 (runecraft.dbrow). Under the level, or without the site's talisman, it crafts **air**
  (the Rune Mysteries talisman) and switches by itself. Runes a essence = level / multiplier + 1 (fire 35, earth 26, water 19):
  Quartz (RC 77) makes 3 fire, 3 earth, 5 water a essence. Only Runelord (99) and Quartz (77) are over RC 5 (saves, 2026-11-28).
- **Banks:** fire Al Kharid (51 ticks to the ruins), earth Varrock east (39), water Draynor (70, risk 120 for a 10-hp bot).
  Runes go in the bank every trip; one load is at risk at a time. Empty bank: one courier trade of 8,100 notes at Edgeville
  (the notes desk, shared with crafter 2), banked there.
- **Talismans:** one a crafter, never used up. Earth: 172 in the Steels' banks. Fire and water: **none existed** (saves
  2026-11-28); the `wizards` pen (farm.rs, 2 Steels, bearded dark wizards at the Varrock stone circle, 2/128 each) drops
  them and the Steels bank them. Bot status.bank shows `fire_talisman`/`earth_talisman`/`water_talisman` (toll.rs VIEW_EXTRA).
  `steward.py` (`talisman_moves`) hands one from the biggest bank to a crafter whose status `altars` says `want: "a <site>
  talisman"`, as a raw `handover` (tag `stw-tal-…`) in both pods, at the giver's nearest bank; re-issued after 30 min.
- **Delivery:** "Altar" is a steward DIRECT_JOBS giver: its own `deliver` entry to the Architect, no hand-over to the steward.
- **Watch:** `ALTAR <site> (crafting <site>), Runecraft …, essence used … (n/h, k <site> a essence), bank essence …, <site>
  runes …, wants …` every 5 min per crafter; `control: altars: <name> Miner → Some(Altar)`; `ALTAR bank empty; holding the
  miners' desk`; `HANDOVER …` for the talisman; status `altars` in `swarm.sh state`; farm `talismans.dropped` for fire/water.

## Watch it
- Triage first: `bots/tools/triage.py --brief 3` runs in every swarm pod (triage skill).
- Status: `SWARM=swarm-rc scripts/swarm.sh state | python3 -c 'import json,sys; m=json.load(sys.stdin)["main"]; print(m["xph_10m"], m["trades"]["avg50"])'`.
- Spectate: `http://mvb-desktop:8899/spectate` (the site home `/` is the Now page).
  - The feed sidecar in `swarm-0` merges every army pod's status: each rcarmy serves `GET /status` on :9300 (Services
    `swarm-status`, `swarm-rc-status`), listed in swarm's control file as `feed_sources`. The crafter's sections come
    from the pod that runs him.
  - Live trips come from the webwalk service.
  - The triage panel still covers `swarm-0` only.
- **Mule** (`swarm/src/mule.rs`): control `"mule": "<name>"` makes that roster member the mule (it's unretired if needed). It
  holds `Desk::Mule` at the site bank. A BankFerry there with no essence hands over its runes and coins, and empties banked
  stock of ≥ 1000 once. Trades log `<ferry> → mule: N runes/coins`. The first drain costs Runelord ~10% xp/h for ~10 min
  (measured 2026-11-17: 134.5k, then 145.5k). Inventory of every account: `python3 bots/tools/inventory.py <saves dir>`
  (copy `data/players/main` out of the login pod first).
- Wake on what matters: `SWARM=swarm-rc scripts/swarm.sh logs 5000 | grep -aE "DESYNC|panicked|restarting|DIED|FREEZE"`
  (or `kubectl … logs -f swarm-rc-0 -c rcarmy | grep --line-buffered …` in the background).
- Server cost: `scripts/ticks.sh 500`. Measured: 46 active bots ≈ 31 ms mean tick (2026-11-14); 475 players ≈ 710 ms,
  over the 600 ms budget, mostly client_out (2026-11-19).

## The host process (dev only, with both swarm pods scaled to 0)
`scripts/rcarmy.sh start|status|reload|stop`. `reload` hot-reloads in place: it snapshots the sessions and re-execs the
rebuilt binary with the sockets kept open (`--resume`). The pods reuse that snapshot code for their keeper handover.

## Measure xp/h honestly
Use `xph_60m` from a window with **no restarts**. Restarts dip the 10-minute rate for ~5 min. Quote it with the
runner count, trades/h (count `→ crafter` lines), declines, and tick ms. Baselines (2026-11-14): ~420 essence/h per
delivering runner (≈2.1k xp/h each at 5 xp/ess); a clean trade takes ≈2 s, so the crafter saturates around ~50 runners.
If the trade queue stays ≥ 3, the crafter (trade desk) is the bottleneck, so stop adding runners.
**xp/h tracks the BankFerry count** (2026-11-24): ferries fell 30 → 22 over two days and Runelord fell 140k → 107k with
slow "open" phases and an empty queue, which looked like a trade or login-order problem but was supply. Check the ferry count
first (`scripts/q sql` on snap, job='BankFerry', hourly) before tuning trades; ~640 ess/h per ferry. Ferries were lost when
a talisman rescue demoted the donor to Miner mid-trade (fixed 6fec269/4511fc9/9c11979).
**Ceiling check (2026-11-25):** back-to-back 8-tick trades = 750/h x 27 x 7.5 = 151.9k xp/h. Measure idle ticks by cause with
`bots/tools/rc-idle.py <events.jsonl> <t0> <t1> [-v]` (pairs each trade's TT, RATE and "→ crafter" lines; the docstring has the pod grep).
The 18:17-19:14 window (8.5% idle, 685 trades/h) broke down as: maze 3.6% (one 211-tick hole), mule hand-over failures plus one
stall 1.5% (the 48/54-tick holes were *not* random events), queue dry ("pick late") 1.65%, close 3t 0.83% (Tourmaline 21/21:
read after Runelord), open 6t with a ferry waiting 0.51%, craft late 0.42%. Fixed in acb388f:
- **Wrong login order costs no tick now:** the giver sends one blind confirm the frame after its accept, and the crafter batches
  accept + confirm when it first sees the offer; buttons on a screen that isn't open are dropped harmlessly (IfButtonHandler).
  TT shows `c.blindconf`/`g.blindconf`. So a giver logged in after Runelord no longer needs a relog (it couldn't fix it anyway).
- **The giver's request rides Runelord's bind anim (seq 791) in its own frames** (`giver_delay_over`, frame C+4), not 2.1 s after his
  xp think: that think ran 300-650 ms late at times. `g.wallclock` in a TT = the anim wasn't seen (fallback).
- **Mule hand-overs:** the crafter's `c.answer` fired in the frame between the two trade screens (his 4 s request guard had expired)
  and closed every rune hand-over 4-5 times + a desk reset, every ~2 h. `c.answer` in a TT always meant a broken cycle; it is
  window-gap guarded now. The giver re-accepts at once when the crafter's offer changes (`g.reaccept`).
- **Maze:** exact-route doors go on the frame we land past them, route steps chain within one think, the Old Man is not talked to
  again inside the maze. Runelord mazes ~0.1/h (13 in 134 h, the most of 131 bots; median bot 3), ~0.35% of ticks long-run.
- **Ferries:** body target = 2 per 3 done miners, capped at 35 (`body_ferry_target`). One per 2 held 32 with 63 miners while miners
  mined ~2x the crafter's use (`ess_flow`); talismans were never the gate (13 in one ferry's bank).
- **After (19:56-20:30, 34 min, 35 ferries):** 720 trades/h, 3.97% idle (was 8.5%), xph_60m 147k, tick 210 ms mean / 356 p95
  at 484 players. close 3t: 0 (was 0.83%); timing slips 0.88% + queue dry 0.62%; the rest (2.5%) was two loops where a ferry
  had just had a genie/old man event in the altar and every trade with it closed "we closed it" every ~4 s until benched (also
  seen ~1/h on 11-24/25). rcarmy now logs `event plan closes the trade: …` for the one unlogged close: read it next.
## Failure catalog (all hit live on 2026-11-14; read before touching the code)
| Symptom | Cause | Fix in code |
|---|---|---|
| "Other player declined trade." | a 2nd pending OPPLAYER4 walks the player after the window opened | one op per side; crafter answers a fresh request once |
| runner leaves mid-trade | offering moves essence out of the inventory → planner thinks "done" | hold while `in_trade()` |
| "X is busy at the moment" for minutes | level-up chat box open on the crafter | auto-dismiss stray chat when the bot has no plan |
| dialogues "timed out (chat None)" en masse | auto-dismiss closed a fresh NPC chat between actions | only dismiss when `!exec.busy()` |
| Aubury "timed out", package gone, no notes | Aubury gives notes on the *next* conversation | stage → sedridor-2 when the package disappears near Aubury |
| "op1 npc N timed out (visible npcs …)" | NPCs only visible within ~15 tiles | walk within 6 tiles first |
| "I can't reach that!" at stairs/ladders | wrong side of a forceapproach loc | engine-verified approach tiles (`_approach` in routes.json) |
| stuck at a wall next to a door after a restart | route resume skipped a door step | resume never skips a door within 8 tiles |
| Runelord fled a triffid, lost the talisman, deadlocked (all ferries queued inside the altar) and walked to the Duke | strange plant (npc 407) ignored → turns hostile (408); rescue only looked on the surface | pick the plant's fruit (`events.rs`); crafter never fetches a talisman; help call after 60 s without xp pulls ferries out of the altar |
| ~60 bots "danger … leaving" at once | flee from any hostile within 3 tiles, but an event npc targets one player | flee only when its face-entity is our slot |
| bot holds 3 items (shortbow, sword, shield) | died: dark wizards (Varrock), highwaymen (by the air ruins) | avoid zones in gen-routes; Duke/Bob/bank recovery |
| `macro_pickaxehandle` in inventory | mining random event broke the pickaxe | Draynor bank coins → Bob's Axes pickaxe |
| Runelord stuck "walk … timed out" at (29xx,45xx) / (20xx,47xx) | random event: Old Man's maze / mime stage | `swarm::events`: maze routes (`scripts/gen-routes.sh maze`), mime copies the npc anim |
| bots "walk maze_N" for 30+ min, `maze_N: leg 0 … timed out` every 2 min (10 bots, 2026-11-17) | a hot reload (or any failed leg) mid-maze re-planned with the start nearest the bot; an exact route resumes only from a waypoint we stand on, so it walked at a first waypoint behind one-way doors | routes.json `_maze` (gen-maze.mts: 50 rooms, each with a route waypoint every tile can walk to): walk to our room's waypoint, the route resumes there (`events::maze_resume`) |
| bots stranded in Yanille/Ardougne/upstairs somewhere | ignored the Old Man/Genie 3× → random teleport (members list) | talk to event npcs that say *our* name (npc overhead text, NPC_INFO masks) |
| "use 1438: not in inventory" at the ruins | died after the quest: talisman gone for good (Duke only re-issues mid-quest) | runner becomes a **hauler**: trades essence to the **Ferry** at the exit-portal tile |
| ferry/crafter "doesn't have enough inventory space" | haulers carry 27 (no talisman slot) | Ferry keeps only its talisman; Runelord keeps only runes + essence (drops the talisman) |
| bot "broke … parking" | no pickaxe, coins, sellables or bank coins | parked (logged out) for this run; needs a coin source (not built) |
| login code 5 / 8 loops | old session still timing out / world reconnecting to login | transient: retry; avoid hard kills |
| hundreds of code-8 then stuck code-5 | burst of fresh registrations (sync bcrypt) | ≥1.5 s login stagger; clear stuck rows: `/rsarmy-db` |
| ~460 bots stuck on code 5 after a world restart (8 → 16 → 5) | every bot relogged at once; the login server's bcrypt (~10–15/s) fell behind, the world gave up after 10 s (code 8), then the late success marked `logged_in` for a dropped socket | `LOGIN_GATE` in rcarmy.rs (2 in flight, 500 ms apart, 30 s timeout, jitter, 2026-11-17); then clear stale rows for *offline* roster bots only (`/rsarmy-db`) |
| Runelord sees every `:tradereq:` but never answers; "trade with X timed out; requeueing" loop, no xp after a world restart | `main.f_xp` (frame of the last craft) survives the relog, but frames restart at 0 per session, so the "craft delay over" check (`frames >= f_xp + 4`) stays false | `delay_over` treats `frames < f_xp` as stale (2026-11-16). |
| Runelord ~5k xp/h for an hour, ferries "thinking" at the site bank, the Varrock courier holding 100k+ notes (2026-11-20) | the bank-desk owner was pulled off the bank by a random event; an owner never plans and released only with no partner current | an owner > 6 tiles off the bank releases desk and partner ("releasing it"); check `pipeline` in `state` first |
| farm: every cow fighter stands still, no kills | it keeps clicking a hide pile that never lands (stale obj / unreachable without a message) | `farm::tick` skips a loot tile after 10 s without the item arriving |
| hide trade reaches the confirm screen, then the giver "I can't reach that!" and it closes | the fight loop ran in the one frame between the two trade screens and sent an attack | no `duel::tick` within 3 s of a trade window in farm mode |
| "PANIC: Hides desk … failed 3x" although hides moved | `desk_tick` success = the owner's *essence* rising (`desk_trade_done` callers per item) | (legacy desk) a new army desk needs its own item check; the hide desk is now on `swarm::desk` (item delta + "Accepted trade.") |
| "Hides desk: trade with X timed out; requeueing" thousands of times (2,930 vs 91 trades), runner never logs `"X:tradereq:"` | the fighter asked from where it stood; the field is 47 tiles long and the server drops an op on a player outside the 15-tile view (`OpPlayerHandler`, `rsbuf.hasPlayer`) with no message | hide desk moved to `swarm::desk` (2026-11-17): the fighter waits next to the desk, and `partner_tick` walks to the owner (> 4 tiles) before asking. Any desk whose partners spread out needs that walk |

## Random events (all of rev 274's that can reach us; content dir "macro events" under server/content/scripts)
| Event | Handling |
|---|---|
| Old Man gift / Genie / Drunken dwarf | talk when it says our name; gift junk (kebab, spinach roll, casket, beer) dropped; genie lamp rubbed → Runecraft (Runelord) / Mining |
| Strange box, mime, maze | `cube_tick`, `mime_tick`, maze routes |
| Strange plant (triffid) | pick the fruit (only its target can: "It's not here for you" → ignore it); fruit dropped |
| Swarm, angry triffid, rock golem | flee when it targets us (portal out of the mine/altar) |
| Lost pickaxe | handle off, head picked up (≤12 tiles), head used on handle, re-wield |
Not reachable for us: fishing, woodcutting, thieving, prayer events, and mining gas (not on rune essence).
**Teleported anyway** (a failed Old Man / Genie, or a blocked maze/mime return): `recovery.rs` takes over. It goes
down floor by floor, walks a `rec_*` route to the tower, and takes the 30-coin boat off Karamja. Log lines are
`RECOVER start/ok/HELP`. All 37 spots are precomputed and tested with `bin/rectest` on a local engine: docs/RECOVERY.md.
If a new spot or landing fails, regenerate with `scripts/gen-routes.sh` (it exits non-zero if any spot has no way back).

## Roles
- **Crafter** (Runelord): lives on the altar's approach tile; crafts; answers each trade request once.
- **Runner**: quest → mine → walk → enter the ruins → trade the crafter.
- **Hauler** (runner without a talisman after the quest): mine → walk → stand on (2984,3288) → trade the Ferry.
- **Ferry** (auto-appointed talisman holder once ≥ 2 haulers exist): waits on (2983,3288), takes a hauler's 27,
  goes in, trades the crafter, exits. One ferry handled 13 loads in 8 min with 12 haulers queued (2026-11-14).

## Fleet-wide event ownership (2026-11-15)
Every random event belongs to one player, so `army::events_observe` keeps a shared registry (`Shared.rand_events`, nid →
owner; `rand_events` in the status json). Every bot reports the event npcs it sees each think. The owner is pinned by
whoever can tell first: the npc faces a player's slot (swarm/golem/triffid/genie), calls a bot's name (longest match:
"Ora Jet" contains "Jet"), or the owner claims it (talked / picked the fruit). `EventCtl::interrupt` never flees from or
picks another bot's event. Strange plants have no face or name, so they're tried one bot at a time, closest first and the
crafter last. A "not here for you" answer marks that bot fleet-wide, and after 20 s anyone may try. Log: `event owner: …`.
Before this, 108 bots fled one swarm, and 13 bots queued to pick one plant.

## Names and the family tree
Founders are the mineral names (`BASE_NAMES`). Every later bot is a founder's child, "<Given> <Founder>" (≤ 12 chars,
`family_names()` in army.rs). `scripts/rcarmy-family.py [Founder]` prints the tree with jobs. Renaming a live account goes through
the in-army queue (`plan_renames`/`rename_step`: park → logout → `scripts/rcarmy-rename.sh old new` renames `account.username`
plus the login server's `data/players/main/<safe>.sav` → relog). One bot at a time, ~15 s each, never the crafter. Everything
else in the DB is keyed by account id. The 62 GeodeNNN accounts were renamed this way (2026-11-15).

## Changing things safely
- New place to walk: add a route to `bots/tools/gen-routes.mts` (`ROUTES`, and `APPROACH` for any loc you op), run
  `scripts/gen-routes.sh` and check every line says `ok`. Never hand-write coordinates for doors or approach tiles.
- New dangerous NPC: add a box to `AVOID` in gen-routes (spawn ± wanderrange + huntrange from `_unpack/225/all.npc`).
- New quest/NPC step: read the NPC's .rs2 first. Choices are matched by option text (`Dialog { choices }`).
  Multi-conversation steps need explicit stage transitions in `update_stage`.
- Test with a fresh `--runners 1` roster before scaling. The roster `bots/data/rcarmy-roster.json` is runtime state
  (gitignored); deleting it restarts everyone at the tutorial with new characters only if the names are new.
