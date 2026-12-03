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

## Altar crafters: the N-altar rune line (2026-11-28; `swarm/src/altar.rs`, branch `rune-line`, audit F14)
One generic crafter for any altar in `site::ALL` (air, body, nature, fire, earth, water; a new altar is a `Site` row in
site.rs plus a `Region` box in world.rs). Each works **solo from its own bank** (audit M1: talismans, not essence, are the
limit); desks and ferries for the new altars are not built (crafter 2's line keeps its own).
- **Start one:** `SWARM=swarm-rc scripts/swarm.sh ctl '{"altars": {"<account>": "fire"}}'`. The account becomes
  `Job::Altar` (status job "Altar"); drop it from the map (`{"altars": {}}` empties it) to send it back to mining. Never
  Runelord, the Mule, the Architect, a Courier, a Steel or a fleet account. A name in `altars` beats `crafter2`.
- **By order (iteration 4):** the Ninth Altar's open Crafter orders open lines with no key: `altar::line_cap` reads
  `fleet::order_bots_ready("ninth-altar", site)` (steward GAPS `site_key` fire/earth/water; `ready` = the talisman exists in a
  bank view), keeps the line 30 min after the order closes, and `rcarmy.rs` deals an online Miner per crafter (event `orders: altar
  lines`). An explicit `altars` entry for the site covers the order first. Never Runelord, crafter 2, Feeders or Couriers.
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

## Fed stretch line (iteration 12, `swarm/src/fed.rs`)
The strong crafter (control `crafter2`: Quartz, RC 89) crafts the owed fire, water and earth **fed by crafter 2's Feeders** while 3+ Feeders are online
(control `fed: false` turns it off). The deal in rcarmy.rs sets it (`fed::set`, event `fed stretch line: Quartz crafts fire fed by the Feeders`) when the strong
crafter holds its site's talisman and the site's order is open.
- **Desk**: outside the ruins, on the exit portal's landing tile (`Site::outside`; desks `stretch_fire|earth|water`, radius 4, ToOwner, 25 essence). Feeders hold no talisman
  for these altars and never go in. The owner takes the load, enters (UseOnLoc talisman), crafts (one altar op), takes the portal out onto the desk tile: ~27 s a load
  (trade 5-8 ticks, the planner's 3 s trade gate, ~20 ticks in the temple): 75 fire, 125 water or 100 earth a cycle, ~9-10k fire/h measured.
- **Feeders** bank at the altar's bank (water: Falador east, walk risk 32; Draynor's is 122), carry 25 essence (water: also 2 food), walk to the desk tile.
  An empty bank sends a Feeder to the Edgeville courier desk for notes (as on the air line). Feeders return to the air altar when the line is off.
- **Owner safety**: `fed::ready` (talisman, rune stack under `bank_at`, bank seen, no foreign runes, water food) gates both planner and desk: while not ready it banks. The desk
  tiles have no hostile spawn within 12 tiles. Water trainees are never dealt (rcarmy.rs): the strong crafter works water.
- **Delivery**: the steward delivers the strong crafter's runes in 5.5k lumps (`ALTAR_LUMP`): each delivery is a ~6 min trip to the Architect while the Feeders wait.
- **Pitfalls found live**: the owner must keep running the desk while holding the load (it books the trade that brought it), or the planner never takes it in; a
  re-deal at a deploy (lines were in memory; now `.tui/altar-lines.json`) turned the owner into crafter 2 and left a stale exec travel (relog it: pause/unpause the Bot).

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

## Changing things safely
- New place to walk: add a route to `bots/tools/gen-routes.mts` (`ROUTES`, and `APPROACH` for any loc you op), run
  `scripts/gen-routes.sh` and check every line says `ok`. Never hand-write coordinates for doors or approach tiles.
- New dangerous NPC: add a box to `AVOID` in gen-routes (spawn ± wanderrange + huntrange from `_unpack/225/all.npc`).
- New quest/NPC step: read the NPC's .rs2 first. Choices are matched by option text (`Dialog { choices }`).
  Multi-conversation steps need explicit stage transitions in `update_stage`.
- Test with a fresh `--runners 1` roster before scaling. The roster `bots/data/rcarmy-roster.json` is runtime state
  (gitignored); deleting it restarts everyone at the tutorial with new characters only if the names are new.

## Reference
Moved sections, verbatim. Read the one for the job you are touching.
- See [references/crafter2.md](references/crafter2.md) for Crafter 2 and its Feeders. Read when touching crafter2.rs or the second crafter.
- See [references/measure-and-host.md](references/measure-and-host.md) for the dev host process and measuring xp/h honestly. Read before quoting xp/h or running the host process.
- See [references/failure-catalog.md](references/failure-catalog.md) for the failure catalog (hit live 2026-11-14). Read before touching the army code.
- See [references/events-roles-names.md](references/events-roles-names.md) for random events, roles, fleet-wide event ownership, names and the family tree. Read when touching events, roles or naming.
