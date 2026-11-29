# Decisions (ADR log)

Append-only. Format: date, decision, why, how to reverse.

## 2026-11-14: Base on LostCity (2004Scape) Engine-TS + Content + Client-TS
- Why: open source (MIT), actively maintained, and already used by the user (`~/osrs/Server`, rev 225).
  It ships a browser client (ideal for MBP oversight) and a full server we can modify at both the
  script and engine level. OSRS-era stacks (RSMod + RuneLite) were considered: the protocol is
  heavier and obfuscated per revision, and the client is Java-only. That's a worse fit for headless bots.
- Reverse: high cost, since everything protocol-specific gets redone.

## 2026-11-14: Revision 274 (Nov 23 2004), not 225
- Why: on 2026-11-14, upstream `274` branches were the most active stable ones (engine commit
  2026-11-11), while `225` engine was last touched 2026-02-23. `289` / `377` are marked WIP.
  The user's earlier checkout was 225. **Confirmed by the user 2026-11-14.**
- Reverse: cheap now (re-clone at another branch via `REV=225 scripts/bootstrap.sh`). It gets
  expensive once `rs-proto` exists, because opcodes and sizes differ per revision.

## 2026-11-14: Everything runs in a dedicated minikube profile `rsarmy`
- Why: the user's requirement. A separate profile keeps it isolated from the existing `minikube`
  profile that hosts the user's MTG site.
- Reverse: the manifests are plain kustomize, so moving to k3s or a real cluster later is cheap.

## 2026-11-14: Bots are headless Rust protocol clients; Java client never used for bots
- Why: the user's hard constraint, and the efficiency goal. An in-engine agent tier stays available for load tests.

## 2026-11-14: Measure before rewriting the server in Rust
- Why: the expected bottleneck is the per-world tick. Engine-TS's actual limits are unknown until phase 1.

## 2026-11-14: MBP access = minikube `--ports` bound to 127.0.0.1 + the Tailscale IP (not `--listen-address`)
- Decision: `minikube start -p rsarmy --ports=127.0.0.1:8888:30888,100.123.76.47:8888:30888,...` (host:NodePort
  for web 8888, game 43594, overseer 8899; see `scripts/up.sh`). The MBP uses the MagicDNS name
  `mvb-desktop` (= 100.123.76.47, full `mvb-desktop.tail3aaeff.ts.net`); docker can only bind IPs, so the
  bind uses the IP and URLs use the name.
- Why: tested first with a throwaway container published on `100.123.76.47:18888`. It was reachable from
  the MBP, with no Windows/Hyper-V firewall change needed (WSL `networkingMode=mirrored`). Unlike
  `--listen-address=0.0.0.0`, this keeps the API server (8443) and SSH (22) of the rsarmy node on
  loopback and off the LAN/tailnet. Cheaper and sturdier than a long-running `kubectl port-forward`.
- Costs: (1) the port list is fixed at cluster creation; changing it = `scripts/down.sh --delete` and
  `scripts/up.sh` (DB lives on a PVC, so it's lost on delete; fine in phase 0). (2) If Tailscale isn't up
  when the node container starts, docker can't bind the IP and the node won't start; `up.sh` checks for it.
  If the Tailscale IP ever changes, recreate the cluster.
- Reverse: recreate with a different `--ports`/`RSARMY_BIND`, or add a port-forward for extra ports.

## 2026-11-14: Phase-0 boot findings (engine 274 @ 5522cd0c)
- Timings (16-core WSL host): `npm install` ≈ 40 s; first boot packs the cache in ≈ 12 s (world ready
  13 s after start); image build ≈ 65 s from scratch; a pod with the prepacked cache is ready in ≈ 4 s.
  A world idles at ≈ 760 MiB RSS.
- **The engine does not read `process.env` at runtime.** It reads only `data/config/world.json`. The
  `NODE_ID`/`LOGIN_HOST`/... names exist only for a one-time migration of a legacy `.env` into
  world.json (`migrateFromLegacyEnv`, `src/util/WorldConfig.ts`). Our container entrypoint
  (`infra/docker/entrypoint.sh`) dumps the relevant env into `.env` and lets the engine generate
  world.json, so we reuse the upstream name mapping instead of maintaining our own.
- Kubernetes service links inject `LOGIN_PORT=tcp://…` (Service `login`), `DB_PORT=…` and so on, which
  clobber the engine's config names. Every engine pod sets `enableServiceLinks: false`.
- No Java is needed: the RuneScript compiler is the npm package `@lostcityrs/runescript`. The webclient
  bundle ships prebuilt in `engine/public/client`, so the image doesn't need `webclient/`.
- Metrics are on the management port: `:8898/prometheus` (not `/metrics`). The same port serves
  `/setup`, which can rewrite world.json, so 8898 is never exposed outside the cluster.
- npm 11 warns that the prisma/esbuild install scripts aren't allowlisted. The image uses
  `npm ci --ignore-scripts=false`, and multiworld `prisma migrate deploy` against MariaDB 11.4 was verified.
- DB: MariaDB 11.4 StatefulSet (multiworld prisma schema); the migration runs as a Job (`db-migrate`).
  SQLite is only for local single-process dev.

## 2026-11-14: Repeatable processes are project skills; a PreToolUse hook guards the MTG cluster
- Decision: procedures live as skills in `.claude/skills/` (9 at creation: deploy, status, recreate, db,
  engine-local-boot, engine-change, mbp-access-test, checkpoint, make-skill). The rule is that a process
  done twice gets a skill. Not-yet-run procedures (upstream sync, adding a world, tick benchmark) are written
  as standards in `docs/DEVELOPMENT.md` and become skills after their first real run. `scripts/check-skills.sh`
  validates them.
- Guard: `.claude/hooks/guard-cluster.py` (project `.claude/settings.json`) blocks minikube/kubectl/docker
  commands lacking the rsarmy target. Verified live: it blocked `kubectl version` in-session. 38 block and
  33 allow cases (incl. `--all`/`--purge` and `docker rm -f $(docker ps -aq)`) in `test_guard_cluster.py`, built from real session commands.
- Why: the user asked to codify standards. The worst failure mode on this host is touching the MTG site, so it
  gets a mechanical check rather than a doc rule only. Every pitfall hit in phase 0 (pkill self-match, zsh
  word-splitting, loose ready-greps, service-link env clobbering) is now written where it'll be read.
- Reverse: delete `.claude/hooks` + the settings entry. Skills are plain markdown.

## 2026-11-14: Upstream is a source, not a target; no forks, private mirrors instead
- Decision (user): consume useful upstream LostCity changes, but never design with upstream adoptability in mind.
  Our `rsarmy` branches diverge freely. Take upstream via `git merge origin/274` or cherry-pick, never rebase,
  because a deliberately divergent branch is cheaper to merge into than to replay. Off-machine copies of our
  branches go to private plain repos `mvb0005/rsarmy-<repo>` (remote `mine`), not GitHub forks.
- Why: the goal is our own server and bot army, not contributing upstream. Upstream-compatibility would
  constrain engine changes (perf work, bot hooks, Rust ports). Supersedes the "forking is a TODO" note in CLAUDE.md
  and the "keep upstream-able fixes separate" advice in the engine-change skill.
- Reverse: cheap in process, but expensive in code once we've diverged.

## 2026-11-14: Phases 1 (measurement) and 2 (Rust bot) run in parallel
- Decision (user): work on the measurement harness and the single headless Rust bot at the same time, with bots
  as the priority. Overrides the roadmap's strict phase ordering for these two only. Phase 3 (swarm) still needs both
  exits, since 1,000 bots without tick-time numbers would be flying blind.
- Why: a single bot doesn't depend on benchmarks, and working bots are the user's focus.
- Reverse: free; it's scheduling.

## 2026-11-14: Main world `world-0` runs `production=true`; bots share it
- Decision (user): uptime first on the main world, and bots live on the same world, so `::spectate` can watch them.
  `engine.env`: `NODE_PRODUCTION=true`, `NODE_RATELIMIT_ADDRESS_LOGIN=0`, `NODE_RATELIMIT_DEVICE_LOGIN=0` (all bots share
  one IP), `NODE_DEBUG=true` (kept).
- What production changes (verified in source): script errors log out the player / remove the NPC (`ScriptRunner.ts`);
  Prometheus cycle histograms are observed (`World.ts:477`); live reload is off; **staff comes from the DB**. Without
  production, `LoginThread.ts:49` forces level 4 on *every* login. Mod commands (`kick/ban/mute/teleto/setvis/broadcast`)
  turn on; dev cheats (`~debugproc`, `::speed`, `::fly`, `::reload`) turn off.
- Bots need `::tele` (staff 2) and `::give` (staff 3): engine `rsarmy` 4757ce4e auto-registers usernames that fully match
  `RSARMY_BOT_PATTERN` (`^bot[0-9]+$`) at `RSARMY_BOT_STAFF_LEVEL` (3). Existing bot accounts were UPDATEd by hand.
- Why `NODE_DEBUG=true`: with `debug=false` the client's IdleTimer packet forces an idle logout (`IdleTimerHandler.ts`),
  which kicks an AFK spectator. Cost: random events can fire for everyone (`PlayerOps` AFK_EVENT is `debug || staff<2`).
- Costs: bot load and bot bugs share the main world's tick. Revisit (a separate non-production bot world) if tick
  time at N bots threatens the 600 ms budget.

## 2026-11-14: `::spectate <name>` mirrors a player's packet stream (engine `rsarmy` 359579e1)
- The watcher's socket receives the target's server→client stream byte for byte (opcode byte re-encrypted per ISAAC), so
  the stock webclient renders it exactly as the target sees it. The watcher's own output is muted, its input dropped except
  cheats, and it is hidden (vis 2). Attach/detach runs a full resync, plus a replay cache for client-side UI state the server
  doesn't track (component text/models, tutorial chat, hint arrow). Same world only. Tested locally with two headless Chromiums.
- Rejected: an invisible follower (no inventory/interfaces/chat) and a second login (the login server allows one session per account).

## 2026-11-14 (later): Bots get no cheats; fresh accounts skip the tutorial through the guide (supersedes "bots at staff 3")
- Decision (user): bots don't get cheat access by default. `RSARMY_BOT_PATTERN` was removed from `engine.env`, so bot
  accounts register at staff 0 like humans. The engine support stays (LoginServer.ts), but nothing sets it.
- Why else: content `death.rs2:48,105` make staff>1 unable to die when `map_live` (= production), so staff-3 bots were immortal.
- Tutorial: the guide's "Do you want to skip the tutorial?" was gated on `map_live = false`, so it vanished when world-0
  went production. Content `rsarmy` 7e405a489 offers it on live worlds too. Bots: accept the design, talk to the guide,
  choose "Yes please.", and `[label,tutorial_complete]` puts them in Lumbridge with the starter kit.

## 2026-11-14: Player saves live on a `players` PVC in the login pod (fixes saves lost on every deploy)
- Bug (found when bot4 got login code 11, "on login, account_id 5 had no save data on disk!"): the LOGIN server
  writes `.sav` files to `data/players/<profile>/` (LoginServer.ts), but the login pod had no volume, *and* the image
  COPYed `server/engine/data/players` from the working tree, so local dev saves were baked in. Every deploy reset
  saves to the image's copy, and accounts that had logged in before were then rejected for safety. The user's
  progress from before 10:52 UTC was most likely lost across the morning's deploys.
- Fix: PVC `players` (2Gi RWO; login stays a single `Recreate` replica) mounted at `/opt/server/engine/data/players`,
  and `server/engine/data/players` added to the dockerignore. Migration: backed up the live saves
  (`.backup/`, gitignored), restored only `mvb.sav` (the others were local-test junk), and reset `logout_time` for the
  `^bot[0-9]+$` accounts so they start fresh.
- Lesson: anything an engine role writes at runtime needs a volume. Check `grep -rn "writeFile\|mkdir" src/server`
  before adding a new role. `scripts/down.sh` (default) keeps PVCs; `--purge` and `--delete` destroy saves.

## 2026-11-14: RC army design (crafter in the Air Altar, runners do Rune Mysteries); no cheats
- **Roles.** One Crafter (Runelord) does Rune Mysteries up to the Duke's talisman and then lives inside the Air
  Altar on the altar's approach tile (2842,4833), crafting each load it is traded. Runners do the whole quest (which
  returns the air talisman *and* unlocks Sedridor's essence teleport), then loop: Sedridor op3 teleport → mine 26
  essence → mine portal → basement ladder → walk 243 tiles → use talisman on the ruins → trade the Crafter → exit
  portal → walk back. Orchestrated in one process (`rcarmy`); player indexes are shared via UPDATE_PID.
- **Why this shape:** a crafter inside the altar never walks, so its ceiling is trade speed (clean trade ≈ 2 s);
  throughput scales by adding runners. Banking isn't needed anywhere.
- **Trade handshake rules (all found live):** (1) exactly one OPPLAYER4 per side: a second pending op walks the
  player toward the partner *after* the window opened, which closes it ("Other player declined trade"); the runner
  requests, the crafter answers each fresh request once. (2) Offering moves essence out of the inventory, so a runner
  stays put while a trade window is open. (3) Level-up chat boxes make a player "busy" to other players until
  dismissed, so bots dismiss stray chat boxes when they have no plan. (4) Never share a tile with the trade partner.
- **Map knowledge from the engine:** routes, doors (incl. unnamed `loc_NNNN` and diagonal shape-9 doors) and loc
  approach tiles (forceapproach) are precomputed with the engine's own collision + PathFinder and verified with
  `reached()` (`bots/tools/gen-routes.mts`). Danger zones (dark wizards south of Varrock, highwaymen south-east of the
  air ruins) are blocked at planning time.
- **Quest facts that mattered:** Aubury takes the package in one conversation and gives the notes on the *next*;
  the Duke re-issues a talisman to anyone mid-quest without one; NPCs are only visible within ~15 tiles.
- **Failures and recovery:** deaths keep 3 items. Mining random events break pickaxes (`macro_pickaxehandle`).
  Recovery: lost talisman mid-quest → Duke; lost pickaxe → withdraw the tutorial's 25 coins at Draynor bank → buy
  from Bob's Axes. (Selling starter gear fails once the shared general store is flooded: its price drops to 0.)
- Reverse: free (bots only). Engine/content untouched by this ADR.

## 2026-11-14: Random events are solved, not disabled; ferry + haulers for talisman-less runners
- The engine rolls random events for every non-staff player (NODE_DEBUG=true). They took the army to 0 xp/h.
  Options were: disable them / make bots staff (a cheat, ruled out) or play them. We play them: talk to event npcs
  calling our name (decoded NPC overhead text), flee golems, solve the maze offline with the engine's collision and
  one-way doors (`tools/gen-maze.mts`), copy the mime's decoded animation.
- Talismans are lost for good on death after the quest. Instead of goblin farming (1/128 drop, needs combat + ground
  items), such runners become haulers that trade a Ferry at the ruins. Generic "trade desk" (crafter, ferry).
- Slot math matters: haulers carry 27, so the ferry keeps only its talisman and the crafter keeps only runes+essence
  (its quest is mid-way, so the Duke would re-issue a talisman if it ever needs one).
- Open: a coin source for broke bots (5 parked), routes home for teleported bots, a second ferry if haulers queue.

## 2026-11-16: Fleet curriculum: generated guides, quests first, no fleet-wide Agility (proposal)
- **Guides are generated, not hand-written.** `bots/tools/gen-guides.py` reads the content source (dbrow/struct tables,
  map spawns, quest journals, `stat()` checks, quest-complete blocks) and writes `docs/guides/`. 63 quests and 15
  skills in about 5 s. Hand-transcribing 105k lines of quest script would rot on the next upstream sync. Limits:
  coded requirements miss forced fights and quest-point gates, and some journals render with small artefacts. Read
  the quest script before building a quest bot.
- **Run energy:** per `Player.updateEnergy`, walking recovers like standing, `floor(agi/6)+8` per tick, and running
  drains 67+ per tick. Sustained speed goes from 1.11 to 1.26 tiles/tick between Agility 1 and 99. On our real loops
  that is −7.2% ticks at Agility 50 and −12.3% at 99, against −38% for unlimited energy. Decision: more bots per
  pipeline and short relay legs beat Agility. Agility goes to logistics bots, or serves as a parking job.
- **Quests first:** quest xp costs engineering once and then applies to every account. Waterfall alone is 27.5k xp a
  bot; Doric's 1,300 Mining is exactly level 10, the Knight's Sword requirement. But most big quests have a
  combat floor that only the journal states (Waterfall: "fight Level 84 Giants"), so tiers interleave combat and quests.
- Reverse: free (docs and tools only).

## 2026-11-16: body runes cutover via a runtime site switch
One `Site` table (site.rs) chosen by control `"rune"`, instead of a separate body pipeline: the bank pipeline's
geometry (Varrock east miners → couriers → ferry bank → ruins → crafter) is the same; only the ferry bank (Falador
east → Edgeville), the ruins/altar and the talisman change. Air stays the default, so a reload is a no-op until the
flag flips. The user chose to cut over live without a local cheat test; the four bugs it hit are in docs/BODY.md.

## 2026-11-16: The fleet runs inside rcarmy (one bot runtime)
- The curriculum fleet started as a separate `fleet` binary, to stay clear of the body-runes work in army.rs. The
  user: "I really don't like that we have multiple systems for this." It lacked rcarmy's hot reload, the fleet-wide
  random-event registry and teleport recovery.
- Now: fleet jobs are `Job` variants (`Job::is_fleet`); rcarmy's session hands them to `fleet::think` after the shared
  parts (reload snapshot, pause, shutdown). One roster, one control file (`"fleet": {size, gatherers, questers}`), one
  status file (`"fleet"` section), one reload. Drop-mining is `Job::Digger`, never `Miner`, so body-mode ferry
  recruiting can't take fleet bots. The standalone roster was imported once (`fleet::import_legacy`).
- Rule going forward: extend the one runtime; coordinate with whoever owns the code instead of forking a copy.

## 2026-11-16: `/spectate`: login-free spectator sockets plus an engine-side "most interesting" director (engine `rsarmy` a56b6a81, webclient `rsarmy` aea97cd)
- The user asked for a native page, "similar to /rs2.cgi but with no login and with 4 windows", that watches the most interesting bots.
- **A spectator is a bare socket, not a player.** Login opcode 19 does the normal RSA/ISAAC handshake, then sends a
  spec (`#0`..`#3` auto slot, or a player name) where the username goes. The engine replies `[2, 0, 0]` and attaches
  the socket to the target's existing `::spectate` mirror (`NetworkPlayer.spectators` is now a `Spectator` interface).
  There's no account, slot, login server, bcrypt or hidden ghost player. Input is discarded at the transport
  (`ClientSocket.state = 3`), so the socket is read-only by construction. A socket with no target gets a no-op packet
  every 8 ticks, which stops the client's 15 s timeout from firing.
- Rejected: four hidden staff accounts auto-logged in with `::spectate`. That costs player slots, needs passwords in
  the page, and uses bcrypt on every login. Also rejected: four `Client` instances in one page, because the
  webclient keeps global state in statics. Each pane is an iframe instead.
- **Ranking lives in the engine** (it runs in k8s and can't read the host's `.tui/rcarmy.json`). Every 5 ticks it
  scores players on smoothed xp/h, hp changes (combat), interacting with a player or other entity, an open modal,
  movement, and crowding. Idle players fill only otherwise-empty panes. Auto slots stay ≥ 24 tiles apart and away
  from pinned panes. The director does nothing while no socket is watching.
- **Switching is deliberately slow:** every attach or switch calls `target.resyncClient()`, which also resyncs the
  *bot's own* client (rebuild, var-cache reset, interface reopen). So: 60 s minimum dwell, then switch only if the
  target is idle, a candidate scores 2× higher, or after 3 min to one scoring ≥ 0.7×.
- Production worlds rate-limit logins per IP (30/min, counted at opcode 14). The pane retry therefore backs off from 5 s to 60 s,
  so a world restart can't lock the MBP out.
- Measured on the cluster (2026-11-16, ~65 players, mid-relog so noisy): mean tick 57.5 ms with the page open (4 panes)
  vs 46.9 ms right after closing it, p95 103 vs 69. Not yet measured with the full army online.
- Follow-up a1b059ee (deployed 2026-11-16): never switch a slot onto a player with an interface open.
- **Incident caused by this deploy:** the world restart started a relog storm. ~470 bots retrying every 6 s
  overload the login server (bcrypt-ts, pure JS, ~10–15 checks/s). The world's 10 s `fetchSync` timeout answers code 8,
  but the login server still marks `logged_in` afterwards, so those bots then get code 5 indefinitely. Any world restart
  with the current fleet triggers it until rcarmy throttles logins (handed to the fleet session). Clearing the stale
  `account_login` rows only helps once the request rate is below the login server's throughput.

## 2026-11-17: Farm mode: the combat family farms cows and chickens; hide runners bank at Draynor (`farm.rs`)
- User request: "point our guard killers at something else", split between cows and chickens, with runners banking
  the hides and feathers picked up for fishing later. The guard pack had died ~1,650 times at Defence 1.
- **Generalized in place, not forked** (one system): a new `duel_mode` beside `guards`. Fighters still run
  `duel::tick`, hide runners are a new `Job` inside rcarmy, and the hide desk is a new `army::Desk` on the existing
  trade-desk machinery (`desk_tick` / `runner_trade`).
- **Per-npc claims instead of the guard pack's shared target**, because both pens are single-way combat.
- **Draynor bank:** no Lumbridge bank in rev 274; Al Kharid has a toll gate; the Varrock road passes the dark wizards.
  Routes `cows_to_draynor_bank` and its reverse are 181 tiles each way.
- **Runners from Miners:** essence supply beat demand by ~150 ess/min (the fleet session agreed).
- Bugs found live (failure catalog in the rc-army skill): stale loot piles froze every cow fighter; a fight op in the
  frame between the two trade screens cancelled the trade; `desk_tick` judged success by *essence* arriving, so every
  hide trade was counted as failed, its partner benched and the desk reset. The fix is scoped to `Desk::Hides`:
  success = hides arriving, and an empty partner isn't requeued.
- Numbers: docs/COMBAT.md "Farm mode".

## 2026-11-17: `/spectate` becomes the dashboard: account picker, selected-account stats, army strip; no background fast-forward (engine `rsarmy` 06c1816e, webclient `rsarmy` ccfa423)
- User request: pick an account from a list to spectate and see its stats; the page also carries overall stats like
  the TUI; fix the pane "catching up and rapidly playing ticks" when the window isn't focused.
- **Fast-forward cause (from the client code):** a hidden/occluded tab throttles timers, but WebSocket frames keep
  queueing. On return, `tcpIn` reads only 5 packets per 20 ms cycle and every queued step is walked, and GameShell's
  frame clock (`otim`, ratio clamped to 25) runs ~10 logic cycles per frame until it refills. Both replay the missed
  ticks fast. **Fix (spectate mode only, players' clients unchanged):** a frame gap of more than 750 ms resets the
  clock, applies the whole backlog in one cycle, then snaps entities to their route head. A test with a 20 s
  main-thread stall in headless Chromium applied 128 queued packets in one cycle, and the next frame showed the bot's
  current state. Queued hitsplats show stacked for ~1.4 s (accepted). Not reloading panes on focus: each attach resyncs
  the watched bot's own client.
- **Stats come from the engine** (authoritative and in-cluster): `/spectate/players` (cached per tick),
  `/spectate/player`, `/spectate/world` (tick ms from `tickRing`). The engine samples xp/h only while a pane is open or
  the JSON was polled in the last 30 s.
- **Army stats are pushed, not pulled:** the engine can't read the host's `.tui/rcarmy.json`. Rather than a new host
  HTTP server plus a new MBP-reachable port (minikube `--ports` is fixed), `scripts/spectate-feed.py` POSTs a condensed
  copy to the engine's existing web port, and the page reads it from the same origin. The POST is unauthenticated:
  anyone on the tailnet could overwrite the dashboard's army numbers. The page renders it as text only, and the payload
  is capped at 512 KB.
- Selecting an account opens one pane (one spectate login). That's human-rate on purpose: production world-0
  rate-limits logins per IP at 30/min, and `MAX_WATCHERS` = 32 is shared by every viewer.

## 2026-11-17: The spectate dashboard moves to its own pod (`spectate-web`, :8899) and gains a map view (webclient `rsarmy` a3a7282)
- User requests: "a map pane where we show the location of every bot", and "make sure to be able to deploy this
  without impacting the live game server". The page was baked into the engine image, so every dashboard tweak
  restarted world-0 (and that restart had just stuck all 487 bots on code 5).
- **Separate Deployment, same origin for the JSON:** `overseer/web/server.mjs` (node:http, no deps; base image
  `node:24-slim` already in the node, so no pull) serves the page and the map and proxies `/spectate/*` to `world-0.world:8888`.
  Host port 8899 → NodePort 30899 was already in minikube `--ports` and unused, so no cluster recreate was needed.
  Game panes stay iframes of the engine's 8888 (cross-origin is fine: the shield and labels live in the parent).
  `scripts/spectate-web.sh` applies only `spectate-web.yaml` and refuses if that manifest names anything else.
  It reports world-0's pod uid before and after (first run: unchanged, cf850685…).
- **Map = the game's own world map** (webclient MapView + `worldmap.jag`) with a dot overlay, not a hand-made image.
  The parent posts plain arrays because the terser bundle mangles property names. Bots at rune altars and instances
  fall outside MapView's extent (x 2048–3648, z 2624–4032; underground z−6400), so they're counted as off-map instead
  of being centred into the void. Many bots share a tile, so a cluster draws as one dot; the legend has the counts.
- Gotcha: a brand-new NodePort answers "connection reset" for a few seconds after rollout; the script retries.
- Still open: the engine's `/spectate` page duplicates the old dashboard. Make it redirect to :8899 at the next
  engine deploy (one system, not two).

## 2026-11-17: Web walking (`swarm::webwalk`) and the first tick-scheduled action (`Action::Travel`, `swarm::sched`)
- User request: "No more routes. We simply specify two points and it finds the most efficient path", including transit,
  teleports and quest shortcuts. Render the path off-tick and store it; bots use cached routes; quote a tick ETA. Web
  walking is the first **event-based** piece: the whole trip, transports included, is encoded as actions on future
  ticks and the runtime fires them on their tick. Paths will also be painted on the spectate map.
- **Data from the engine (the oracle):** `scripts/gen-webwalk.sh` (bots/tools/gen-webwalk.mts, 5 s) exports the
  engine's collision after `gameMap.init()` (123,676 zones, 4.3 MB, doors closed, entity bits masked) and 2,675 doors.
  Each door is classified by the handler the engine itself would run (`ScriptProvider.getByTrigger`): 822 open in
  place, including members gates and the Duel Arena gates, which only guard `~open_gate`. The open state is simulated:
  the open variant's collision is added, and a diagonal door blocks the tile beside it. It also exports 1,036
  transports: 1,020 loc ops with landings parsed from their handler blocks, 4 boats, 7 teleport spells, and the glory
  and games-necklace destinations. Output is gitignored and stamped with the engine/content SHAs.
- **Rust port, golden-tested:** `webwalk::pathfinder` is the server's own move-click BFS (128×128 box, 25 turn points,
  moveNear). It matches the engine on 6,000 `canTravel` and 600 `findPath` samples. The renderer runs Dijkstra over every
  tile with door steps and transport edges, then cuts legs the server walks exactly, certified with that BFS. 0–300 ms
  per render, on a background thread.
- **Costs:** a step is 0.75 tick-equivalent, and exposure costs nav.rs's price (one step per hostile spawn in reach).
  `MAX_RISK` 330 is a hard cap: retries at 4× and 16× the danger weight find the safer way (the boats) before refusing.
  Fares are checked cumulatively along the path, so one fare from Ardougne is refused (Jo Miller's 41-coin strand), and
  consumables cost 1 tick per coin of store value.
  Teleports are used only at the start of a trip.
- **Trade-off:** fragile bots now take longer, unexposed routes. Lumbridge → Draynor bank is 258 tiles at risk 0
  instead of the old 167-tile route at risk ≈300; the old route was under the cap, so nav took it. Lower `DANGER_MT` in
  render.rs to trade safety for speed. All 238 named routes render; the 26 that cross White Wolf Mountain are refused
  without a fare, as nav did.
- **Scheduler:** `sched::Timeline` events have a predicted duration, so every event has a scheduled frame. An event
  fires on the frame its predecessor completes, which is its scheduled frame when the prediction holds. A door completes
  blind one frame after its op, because bots don't model locs. Retries come only when an event is clearly dead
  (tick-perfect first, slow fallback).
- **Measured live** (local world, `travelbot`), predicted vs actual ticks:

  | Trip | Predicted | Actual |
  |---|---|---|
  | Lumbridge → Draynor bank | 90 | 90 |
  | Lumbridge → Draynor bank (low energy) | 150 | 150 |
  | Duke's floor → spawn (3 doors, stairs) | 22 | 22 |
  | Wizards' Tower basement ladder | 2 | 2 |
  | Tower ladder-room door | 8 | 8 |
  | Port Sarim → Karamja boat | 16 | 18 |
  | Karamja → Varrock (Varrock Teleport, no fare) | 4 | 4 |
  | world-0, fresh account: Lumbridge → Falador west bank | 250 | 283 |

  Every event fired on its scheduled frame on the exact trips. On world-0 the bot ran out of run energy one leg early
  (it carried items; the model assumes weight 0).
- **The ETA is an estimate, not a promise (user, 2026-11-17: "no need to be tick perfect").** Measured trips go into
  `cache.jsonl` and can calibrate it. Don't tune the energy model for exactness.
- **Gotchas:**
  - A door another bot opened stays open for 500 ticks. A diagonal door's open variant then blocks the tile we planned
    to stand on (the tower ladder room).
  - The Musa Point sailor tile can be left but not entered: boats board from any tile within 2.
  - A harness that dismisses chat boxes kills the boat dialog.
- **Not yet:**
  - The army and fleet still use named routes (`nav.rs`, `routes.json`). Migrating callers and deleting the named routes
    is next, coordinated with their owners.
  - Paint on the spectate map.
  - Quest shortcuts behind untransmitted quest varps can't be seen in `w.varps`, so they stay off.
  - Npc-tracking goals.

## 2026-11-17: The whole fleet travels by web walking (hard cutover)
- User: "migrating the whole fleet. I don't want a gentle cutover. We can have trial and error at scale." Every fleet
  trip in fleet.rs, plus the mule, is now one `Action::Travel`:
  - `go()` returns the Travel; a failed render returns None, which means a HELP hold.
  - Nearest bank by path uses one multi-goal render (`Goal::Any`).
  - With map data, the fleet's recovery hops are gone: Travel handles stairs, cellars and Karamja.
  - The old route graph remains only as a fallback when there's no map data.
- **Arrival rule, found at scale (three regressions, each fixed live the same hour).** `Goal::near(c, r)` means
  standing in a walkable area (doors closed, within r of c) that touches the centre. When only a pocket of 4 tiles or
  fewer touches it, any area within r counts.
  - Chebyshev failed: the quester stopped outside Juliet's shut door.
  - "Walk to the centre" failed on the Varrock west bank goal behind the booths and on willow_market's centre in a
    pocket between trees and the river.
  - "Largest area" sent cooks beside the Rimmington range out of the room: 1,722 re-plans.
- **Cache semantics version** (`RENDER_VERSION`): renders made under an older rule were being joined by bots they no
  longer fit. That produced 1,035 "ended short" re-plans at the Falador east bank. A join now also requires the
  trip's end to be in the goal.
- **After the fixes:** 177 trips, 0 re-plans, 0 failed trips. The prediction was exact on 131 and within +1 on 36.
- **A/B against the old named routes** (local world, fresh accounts, full energy; ticks):

  | Trip | Old | New | New without the danger cost |
  |---|---|---|---|
  | tower → air ruins | 131 | 152 | 112 |
  | Lumbridge → Draynor bank | 84 | 91 | 84 |
  | castle → tower ladder | 126 | 135 | 112 |
  | Varrock bank → Falador bank | 237 | 243 | 243 |

  The scheduler's execution is as fast or 11–15% faster on comparable paths: tick-exact doors and ops, and clicks
  chained on the arrival tick. As deployed it is 3–16% slower, because low-level bots pay to avoid hostile reach
  (`DANGER_MT`, nav's price) and take longer paths. That's a policy knob, not the scheduler.
- **Open:**
  - Stations (ranges, furnaces, anvils) should use `Goal::Loc` (reach semantics) rather than near-a-point.
  - Bots stranded west without both fares are refused at exposure 332 > 330, and their retries count toward relogs
    (fleet assignment).
  - The RC army (army.rs) is still on named routes.

## 2026-11-17: Quester runs use server accounts + explicit password, with batch orchestration and quest inventory banking
- Why: scale testing moved from throwaway users to real server accounts from live MariaDB (`scripts/db.sh` queries on
  `account`, `account_login`, `hiscore_large`). Some real accounts use `rsarmy-rc` and not the fleet password, so
  `questbot` now accepts `--pass` instead of hardcoding one credential. To run many users reproducibly, we added
  `scripts/questbot-batch.sh` (parallelism, stagger, retries, timeout, per-account logs, summary). We also enforced a
  quest invariant in the planner: before each step, bank all inventory items not explicitly required by that quest.
  Verified by `cargo test -p swarm quest::` (25 passing tests in this worktree).
- Reverse: low cost. Remove the `--pass` arg path from `questbot`, delete the batch script, and drop the pre-step bank
  rule in `quest::plan` to return to prior behavior.

## 2026-11-17: The hide desk moves onto the shared trade engine (`swarm::desk`); the army's `Desk::Hides` is gone
- **Symptom:** 2,930 "Hides desk: trade with X timed out; requeueing" against 91 completed hide trades over the whole
  farm run. hides_banked stayed at 0 after the last restart, and fighters at the give threshold stood still.
- **Root cause:** the trade request never reached the runner. Over the farm period, the runners logged about 90
  `"<fighter>:tradereq:"` lines and 91 trades completed, so almost every request that arrived became a trade. The
  timeouts were turns with no request at all: Ada Steel had 358 timeouts and 0 requests heard. The legacy desk picked
  any fighter in the cow field (z 3254–3300, 47 tiles long), and `runner_trade` asked from wherever the fighter stood.
  The server drops an OPPLAYER on a player outside the requester's 15-tile view (`OpPlayerHandler`: `rsbuf.hasPlayer`,
  `BuildArea.PREFERRED_VIEW_DISTANCE = 15`) and sends no message. Ada and Pip stood at (3259,3260)/(3260,3259), 20
  tiles from the desk, and took turns timing out every 12 s while everyone else queued behind them. It was not the
  `DESK_OWNER` static: the timeouts dominate inside single reload segments too.
- **Fix:**
  - The hide desk is `farm::HIDE_DESK`, a `desk.rs` desk with flow ToOwner, load all hides, radius 26 (the whole
    field), a 12 s timeout and IfHolding requeue.
  - The runner runs `owner_tick`. The fighter runs `partner_tick`, which on its turn walks to the owner when it is
    more than 4 tiles away, and the fighter waits in line next to the desk.
  - The holder is resolved from the roster each think and stored in `Shared.desks["hides"].owner`, not a static. It is
    the first runner at the desk with room, kept mid-turn.
  - Everything else in `desk.rs` applies: one op per side, the screen-gap guard, success = item delta + "Accepted
    trade.", benching, believe-the-window, RATE lines.
  - `army::Desk::Hides` and `hides_q` were removed, so two engines can't run one desk.

## 2026-11-18: The RC army on a schedule: beat dispatch, walking ferries, talisman transports, event-driven fast path
- User, in steps:
  - "switch the RC army… optimize for minimum travel… fully cut over to a fully scheduled machine… keep a queue on N,
    dispatch a runner that arrives just in time";
  - "an agent leaves the bank every 8 ticks on the dot";
  - "we should always walk to stay on beat" / "the ferries can run back";
  - "add talisman usage to the web walking";
  - "keep the longest tick perfect streak as a metric".
- **Army travel:** `travel_to()` replaces the named-route helpers when map data exists. The `fast` profile (minimum
  travel) drops the soft danger cost and the risk cap but keeps the AVOID boxes. No way means `hold()`.
- **Dispatch** (`swarm::dispatch`, live 2026-11-17/18):
  - A loaded BankFerry at the bank leaves on the crafter's beat (one per C).
  - The rule L < T/C + N is the guard rail: catch up when behind, paced at C/2 (instant catch-up arrived in batches);
    skip beats when ahead.
  - T is measured release → arrival in the altar, not → trade, which fed the queue wait back into the limit.
    Registrations made mid-trip after a reload aren't samples (they read 30 s and starved the crafter: xph10 116k).
  - N = 3 (N = 2 left the crafter waiting: xph10 131k).
  - Ferries walk while loaded, so trip time is constant, and run back empty.
- **Talismans:** rune ruins (use talisman → altar, from runecraft.dbrow) and exit portals are transports. A ferry's
  loaded trip bank → altar is one timeline: Edgeville → body altar predicted 62t, actual 62t.
- **Results:**

  | | Before | After |
  |---|---|---|
  | crafter queue | 14 | ~3 |
  | ferries standing in the altar | 11+ | ~5 |
  | arrival gaps at the altar (mean, last minute) | batches | 4.3–5.4 s (4.7) against C 4.95 s, none under 2 s |
  | xph10 | 134.6k | 138–141k |
  | trade cycle (avg) | 8.8 t | 8.0 t |
  | world-0 tick mean / p95 | 351 / 635 ms | 339 / 408 ms |
  | over-budget ticks per 100 | 8 | 0 |

  Tick-perfect streak 40+ after the last reload (every cycle 8 t).
- **Bot-process efficiency** (`swarm::prof`, PROF line): 487 bots ≈ 0.5–0.7 of one core, 124 MB. Thinks dominate:
  ~2,000/s at ~280–480 µs, mostly the shared-lock and roster scans, every bot 3–4×/s. The event-driven travel fast
  path (only the timeline per frame, a full think every 3 s or when the trip ends; a terminal status parks in
  `exec.held`) cut a traveling think from ~450 µs to 8–24 µs. Next: the same for every passive action (mining,
  holding, waiting) and a name-indexed roster.
- **Server side:** client_out is ~64% of world-0's tick. A bulk bot gateway (zone state once per tick, per-bot
  private deltas, batched inputs) would remove the N² per-viewer encoding outright; worth measuring before a Rust port
  of the encoder.

## 2026-11-18: Web walking danger is level-relative for sturdy bots
**Context.** The danger layer was one switch: fragile bots (first combat < 40, then the user's hp < 25 rule) got every
hostile spawn and every no-go box, sturdy ones got nothing, the wilderness included (rev 274 has no ditch). The user: "PvP
isn't an issue, just the monsters there that could kill."
**Decision.** Fragile bots (base hp < `FRAGILE_HP` 25) keep the old model unchanged (10 fragile renders byte-identical).
For the rest, a spawn weighs ⌊16·maxhit/hp⌋ per tile it would attack on: the engine's too-strong skip (combat > 2×
vislevel, outside the wilderness, for hunt modes with `check_nottoostrong=outside_wilderness`) is applied per tile.
Weights sum per tile; DANGER_MT cost and the MAX_RISK cap use the sum. An AVOID box holds while a spawn inside weighs ≥ 2
(≤ 8 max hits) and attacks; the wilderness box is fragile-only. Max hits come from the content's formulas
(`gen-danger-npcs.py`): melee/ranged from stats and bonuses, magic from the spells the npc's AI casts, floors for
dragonfire (50) and other custom attacks (level/4 + 1); a missing npc counts as deadly. Base levels (from xp), not current:
a hit must not flip a bot to fragile mid-trip. Views are memoized per distinct per-npc weight vector, which is also the
cache key (RENDER_VERSION 7).
**Evidence.** Profile matrix (`webwalk --hp/--combat`): the black knights' box blocks hp 29 and costs risk 122 at hp 38;
the dark wizards' box holds up to combat 37 and opens at 45; Steels pass the scorpions (too strong). Live on a local
engine: hp 38/cb 36 into the knights' box and back, 0 damage (routed round them); hp 29/cb 34 to z 3600 in the
wilderness and back, 2 damage.
**Consequence.** Sturdy bots now use low wilderness where nothing there threatens them (Monastery → 3165,3500 via z 3537).
The thresholds (16, BOX_WEIGHT 2) are first guesses: watch the Steels' deaths per hour.

## 2026-11-18: A sturdy bot's risk budget grows with the food it carries
**Context.** Waterfall Quest's dungeon legs (Golrie's crate → gate 375, gate → Glarial's tomb 364-421) were refused for an
hp-38 Steel by MAX_RISK 330: nine hobgoblins (max 3, weight 1 each) over a long walk. The weights are honest (13 max hits to
kill, but many of them for long); the quester's survival layer (food, eat on the hit tick) is what makes such a walk safe
(fire giants: no eating died 2/2, tick eating 0/2).
**Decision.** For sturdy bots the cap is `MAX_RISK × (hp + total heal of carried food) / hp`, read from the inventory
(`quest::survive::FOOD`), not an exec flag: no caller plumbing, and a bot that ate its food sees the smaller budget on its
next plan. Fragile bots keep the fixed cap (renders identical). The budget is in the cache key in steps of 50.
Also fixed in gen-danger-npcs.py: the custom-attack floor fired for any npc with a handler (shadow spider 14 → 5, its
melee formula); handlers' `@label` jumps are followed (god mages 14 → 20, their god spells); zaps use their own max hit
(chaos monks 8-13); the resolver no longer reads spells out of the shared combat library procs (chaos druid 4 → 2).
**Evidence.** hp 38/cb 36: crate → gate and gate → tomb refused without food, routed with 14 heal or more (budget 451).


## 2026-11-18: A generic courier (`Job::Carrier`), and its first phase trains Magic
**Context.** 81,402 iron ore sat in 22 Ardougne-hub Diggers' banks while the 4 iron smiths at Falador and Varrock were
starved (Quartermaster: 27 notes, hands out at ≥ 28). The user asked for a courier, then a **generic** one: about 3,
farming law runes by default and delivering only in large quantities, with "0 chances with big courier loads". The rules
for rune training: never too many runes at once, always an escape plan, always food.
**Decision.** One role, `Job::Carrier` (courier.rs, docs/COURIER.md), planned by the fleet and drafted from the best
Thieves (Thieving ≥ 46, the Ardougne chaos-druid tower's lock). `Job::Courier` already names the RC bank pipeline's note
carrier; it gets folded in later rather than renamed now (the rosters serialize the name). A loaded leg must render
at risk 0 for the courier's real caps.
- **Teleport:** for a combat-3 thief the walk from Ardougne via Karamja is risk 56, it reaches 0 only at combat 89,
  and Falador Teleport is 15 ticks at risk 0. So the couriers train **Magic 50**. At hp 10 that's combat 27, which the
  druids (vislevel 13, `ranged` huntmode) ignore, and it unlocks the teleport at 37.
- **Training:** strike spells on the Falador-farm chickens (max hit 0) and the cows beside them, with a staff of air from
  Zaff (memberstaffshop slot 3; sold out → air runes from Betty for 15 min).
- **The user's rules, as hard gates:** rune batches of 100 casts, bought only when the last is spent; never casting under
  3 food (the cooks' dropped shrimps at Rimmington); the tick-eater every frame; out of food at ≤ 4 hp → the nearest bank.
**Evidence.** Death keeps 1 note of a stack (death.rs2 `inv_moveitem … 1`). The tower door opens freely from inside
(locked_door.rs2: `$entering = false` isn't locked), and its trap does hp/10. Laws in hand: 96 (Monk's Friend, 12 Steels).
**Consequence.** New `Action::CastOnNpc` (OPNPCT), one cast per action. Shops buy 10/5/1 toward an `AtLeast` target, for
every shop caller. Next: the law farm, then shipments (docs/COURIER.md build order 2-3).


## 2026-11-18: Supplies v1 (`supply.rs`, `Job::Buyer`), and the Steels train Defence
**Context.** Training fresh accounts for the frozen-waste nature talisman farm (Defence ~45) needs gear bought for them,
and Defence trained. The 2026-11-15 rule was "Defence is never trained" (duel.rs). docs/COMBAT.md, "Training plan from a
fresh account", models duels against monster sites: monster sites absorb only ~15 bots for Defence, and duels are the only
method that scales, at about -30% accuracy once partners have Defence. The user, after reading the plan: "just get a v1 of
this going and we can adjust it with lessons learned."
**Decision.**
- **Defence** trails the lower of Attack/Strength by `duel::DEF_LAG` = 10. This applies in every combat mode (duels,
  farm, guards), since they share `style_for`. Steels at Defence 1 start training it on cows at once.
- **Supplies v1** is one demand book (a module static, refreshed by orderers, 120 s expiry), one Buyer (control
  `"buyer": "<name>"`, like the mule) and one handout desk (`supply_out` at the Al Kharid bank, `desk::Flow::ToPartner`).
  The first consumer is the Steels' scimitar ladder (Zeke's, Al Kharid). A Steel in combat mode orders the best scimitar
  its Attack wields that beats what it carries, and walks to the desk only once the Buyer holds it. The Buyer takes
  coins from the treasury's `coin_out` desk.
- `Job::Buyer` is **written to the roster as "Miner"**. A binary from before the variant would fail to parse the whole
  roster and start over with an empty one. The control poll re-applies it within 2 s.
**Known v1 limit.** Most Steels are past Attack 20, so most orders are mithril scimitars: Zeke restocks one per 4,000
ticks (40 min). First adjustment if they queue: buy the best tier in stock that still beats what the orderer carries.
**Next.** More wares and shops (armour, quest kits), Buyer circuits, the generated shop catalog (docs/COMBAT.md "Supplies").
**Live lessons (2026-11-18/19, each a fix on main).**
- **Delivery, not pickup (user: "Buyer delivers").** Steels quest nearly all the time, and their 5-minute rests ended
  before any walk to Al Kharid did. The Buyer now walks to the orderer and trades where it stands, and the orderer drops
  only a travel, walk or wait step for the trade. First two deliveries: Sol (14-tick trade), Cy (5-tick trade).
- **Never plan the Buyer as a Miner.** The roster stores it as "Miner" for older binaries, so after a reload Flint ran
  the miner plan for one control poll, and its junk drop threw away the mithril scimitar it was delivering. The Buyer
  is now restored from the control file at roster load.
- The stranded check recycled the Buyer waiting at its desk, so the Buyer is exempt.
- A just-relogged Steel reads every level as 1 until its stats arrive, and ordered iron scimitars. Orders wait for the
  stats.
- A one-shot 60 s hold on the orderer left Ula beside Flint for 25 min. The hold now lasts while the Buyer serves, and the
  Buyer gives up after 3 min beside them or 8 min in all.
- **The Buyer died chasing orderers.** A non-fleet session runs exec in the RC army's "fast" mode, which ignores web
  walking's danger caps. Flint died 4 times (Catherby) and dropped two mithril scimitars and ~30k coins. The Buyer now
  travels capped, and an orderer it can't reach safely is skipped. Also, once offered, the item leaves the Buyer's Live
  inventory, so the orderer stopped accepting: it now reads the trade window.
- Mithril restocks 1 per 40 min against 17 orders. Until it's back, the best lower ware that's still an upgrade goes
  out instead, and each trip buys at most the shop's base stock.
- **Every delivery stalled at the confirm screen (2026-11-19, 0 handouts in an hour).** A trade has two screens, with one
  frame between them where no window is open. On that frame the Buyer's ware sits in its offer, not its inventory, so it
  read "nothing to give" and dropped the delivery. Its desk stopped running, and the orderer waited at the confirm screen
  until the 20 s watchdog closed it. Then the ware came back a tick late, and the Buyer walked to Zeke's for another.
  Found by logging both sides of a window open 6 s. Fix: the Buyer's desk runs its own trade to the end, a ware in the
  offer counts as held, and the Buyer plans nothing for 3 s after a window. The next 4 handouts took 6–19 ticks each.
  Lesson: **any desk owner whose job state is derived from its inventory must count `trade_mine`.**
- **The army froze for 15 min (2026-11-19 16:33).** `deliver_plan` read `Shared` while holding `BOOK` (added in
  de42d13 for the unsafe-path skip). The 1 Hz status writer holds `Shared` and calls `supply::status`, which locks
  `BOOK`. That's an ABBA deadlock: all 4 tokio workers parked, CPU 0, `rcarmy.json` stale. Fixed in 91f9208 (read
  `Shared` first), found by the `debug` agent. The lock-order comment at `BOOK` was already right; the code broke it.

## 2026-11-19: Debuggability first: one status record, one triage, ship then verify

**Context.** About 25 jobs report failures in their own ways: quest STUCK lines, desk RATE lines, FAIL lines,
watchdog lines, HELP holds, per-module JSON. Debugging meant reading code and logs by hand. Validation inside each
agent (90–170 calls per fix, often forked from a large parent) used 2.1 G of 4.7 G tokens in two days. The user asked
for a unified job system, a unified watchdog, automated targeted triage, a debugger for all tasks, and a better
spectator, before going further.

**Decision.** Unify the *reporting* interface first, and leave the planners (`army::plan`, `fleet::plan`, courier,
mule, `quest::role`, supply) alone until the common record shows where they really differ.
- **One status record per bot, every job:** `rcarmy.json` `roster`, with job, site, task, state, `for_s`, hp,
  main_if, pos, fails, last_error and last msgs (`Live`, filled where every session already updates its status).
- **One triage:** `bots/tools/triage.py` classifies every metrics event, plus stalls from the roster, into
  severity-weighted classes. It groups them by job × class × place, clusters groups that share bots (one root, many
  symptoms), ranks by severity × distinct bots, and writes debug briefs with the bot's last events and live record.
  It suppresses paused bots and reload windows.
- **Ship, then verify:** agents ship on unit tests and record the expectation in `bots/tools/fixes.py` (scopes
  quest/job/bot). The verdicts are NOT-LIVE, REGRESSED, CONFIRMED, PENDING and STALE.
- **Agents:** `watchdog` (haiku, read-only) → `debug` (sonnet, one brief: fix, instrument or hand off) → `quester`
  (opus). The orchestrating session runs the loop; no forks. Skill: `triage`.
- **Spectator:** the feed carries the record and the clusters; the page gets a "triage 4" view, an incident panel,
  badges and the live record.

**First live run (same day).** The watchdog pass cost about 52k tokens. Three debuggers cost about 70–85k each:
- the Steels' "Wizards' Tower basement" was really Waterfall's chalice room, a closed pocket (fixed);
- Waterfall MakeRoom banked Golrie's key (fixed);
- fisher deaths are unpicked triffid events (instrumented).

All three reloads were then REFUSED (preflight /crc timeouts), yet counted as shipped. Hence `rcarmy.sh reload` now
exits 2 or 3 and the ledger has NOT-LIVE. The army also froze for 15 min (every session parked): an ABBA deadlock in supply.rs
(`BOOK` then `Shared`), fixed in 91f9208 (see the Supplies ADR).

**Reverse.** Low cost: the tools and agents are additive, and the roster record is extra JSON.

## 2026-11-19: Bots are Kubernetes resources
**Context.** The bot army was a host process outside the cluster (against CLAUDE.md's "done = runs in the cluster"),
with its roster and control in JSON files, and every change shipped to all ~490 bots at once by hot reload. The user
wants releases through Kubernetes, each routine in its own pod, and asked whether the bots could be Kubernetes resources.
**Decision.** Use a `Bot` custom resource (rsarmy.dev/v1) per account: the spec is the desired state (job, group,
paused, site), and the status is a throttled summary. Group processes (`rc`, `fleet`, `steels`, `supply`) act as
controllers over their label. Not pod-per-bot: that's ~490 pods against the kubelet's 110 per node, for one TCP
socket each. Live data (positions, desks, trades) stays out of the API server. `status.owner` gives one owner per
bot. Bot objects come from an import tool, not kustomize. The kube client is pinned to context `rsarmy`; the current
context is the MTG cluster. Phases and the group links: docs/BOTS.md.
**Reverse.** Moderate: the host process still runs from the roster file without `--kube`.

## 2026-11-19: Deploys without logouts: a keeper sidecar holds the sockets
**Context.** In the pod, every deploy was a rollout: ~490 relogs at ~40/min (12 min offline), so fixes waited for a
release train. A TCP connection can't move between pods (the old pod's network namespace goes with it).
**Decision (the user's idea).** Containers in one pod share a network namespace, and a pod's container image is
mutable in place: the kubelet restarts only that container. So a tiny `keeper` native sidecar holds the sockets while
only `rcarmy` is replaced.
- On SIGTERM, rcarmy reads its own pod. A deletionTimestamp means log out. Otherwise it snapshots each session, as the
  hot reload does, and passes the sockets to the keeper (SCM_RIGHTS over a seqpacket socket on an emptyDir).
- The new container takes them and resumes.
- The StatefulSet is `OnDelete`, and `swarm.sh deploy` patches the pod.

Verified with three test bots: the handover, the resume, and that they kept chopping; a pod deletion is a clean logout.
**Gotchas.**
- An apply that also changes `updateStrategy` is rejected while `rollingUpdate` is set. Patch the strategy first.
- An apply with `replicas: 0` scaled the army down and deleted the running pod. Replicas are no longer in the manifest.
- A test army enlisted live accounts (Woodcutters don't count as runners); the login server refused them. That's an
  argument for per-group namespaces and credentials.

**Live result.**
- The first live deploy handed all 486 over, but the server logged every one out. The feed sidecar, as PID 1, ignored
  SIGTERM and held the restart for its whole 60 s grace, so the silent gap was 76 s. The engine's TIMEOUT_NO_RESPONSE
  is 100 ticks, about 71 s at today's tick rate.
- Fixed: the feed exits on SIGTERM, and deploy restarts rcarmy alone, then the feed.
- Second live deploy (704a11d): 473 sessions handed over in 3.1 s, all resumed, a silent gap of 4 s, and 0 LOGOUTs.
  World players went from 464 to 486 while the earlier relog finished.

**Reverse.** Keep `rcarmy` without RSARMY_KEEPER: SIGTERM then logs everyone out, as before.

## 2026-11-19: Web walking as a service pod
**Context.** Each army pod rendered its own trips. The cache sat in the container's filesystem, so every deploy
emptied it, and each pod learned separately. Map or renderer updates needed every army redeployed. The spectate map
only got `swarm`'s trips. The user's reasons for extracting it: easy updates, a shared cache, and spectate.
Measured first: walking cost about 2 ms/s of CPU per pod, and big searches already ran off the session tasks, so CPU
was not a reason.
**Decision.** `webwalkd` (StatefulSet `webwalk`, port 7070) owns rendering, the cache on its own volume, the ETA
history, and the live trips, which it merges and posts to spectate-web.
- The armies keep a read-only graph to execute steps with (`can_travel`, caps), and look trips up through a memo plus
  worker threads (`webwalk/remote.rs`): a think never waits.
- Unreachable means they render locally for 30 s, so a walker rollout never stops a bot.
- They're switched on by the control file's "webwalk" key, not an env var, so it was a zero-logout change.

Result: the pod uses 58 MiB; the cache was seeded from the host (9,364 current renders kept, 7,894 stale dropped);
the first minute served 53 hits and 354 joins against 8 renders; the spectate map shows 36 trips, 21 of them rc bots.
**Reverse.** Set "webwalk" to "" in the control files: the armies render locally again.

## 2026-11-20: Woodcutters fletch; the shaft crew moves up one-for-one; woodcutters in their own pod
**Context.** The user wanted woodcutters to make arrow shafts with their logs, dropping down to the log tier their
Fletching needs. In rev 274's content (cut_logs.dbrow) only normal logs make shafts (15 a log); oak and willow make
bows only (shortbow 20/35, longbow 25/40). The normal-tree sites feed about 44 bots of 106 woodcutters. The only knife
near the sites is one ground spawn upstairs in Varrock (~50 s respawn).
**Decision (user's choices).**
- A full load is fletched before it would be dropped (`Action::Fletch`: knife on logs, Make X, the count, then silence:
  any client op closes the modal and clears the weak queue that runs the batch). Shafts stack and are kept (banked at
  3000); bows are dropped.
- The 44 on normal trees are the shaft crew. Woodcutting level no longer promotes a woodcutter; `fletch_swaps` does:
  a bot with the next tier's Fletching (20 oak, 35 willow) and Woodcutting trades sites with the bot up there with the
  least Fletching below it. Loads never change, and once nobody lower is left the normal trees keep making shafts.
- One Cutler (`Job::Cutler`, control `fleet.cutlers`) stands on the spawn and hands knives out at `knife_out`, the first
  upstairs desk (`DeskSpec.level`). At most its stock in woodcutters set out at once (claims).
- The woodcutters run in pod `swarm-wood` (group `wood`, `fleet.mode`). They relogged once at the split.
**Surprises.** desk::near only served level 0; a Cutler saved as a siteless Woodcutter was dealt a fishing site on the
first reload (now saved at site "cutler" and restored by think); World.chat stays set after a make-menu pick, so the
step compares `chat_seq` to see a fresh menu.
**Reverse.** `fleet.cutlers: 0` stops knives (bots drop logs as before); `scripts/swarm.sh` has no unsplit: relabel the
wood Bots to fleet, delete swarm-wood, set swarm's fleet.mode to "all".

## 2026-11-20: A displaced bank-desk owner releases the desk
**Context.** Runelord fell from ~145k to 5k xp/h for about an hour. Gwen Scoria claimed the miners' desk at Edgeville
at 18:03:55; a genie event at 18:04:09 left her 14 tiles off the bank. The desk owner never plans (rcarmy.rs
`rescuing`), and it releases the desk only with no partner current, so she held it for good: no ferry took notes, the
Edgeville courier kept 2.6k (over COURIER_LOW), and Wren Chert, the Varrock courier, collected 120k notes without leaving.
**Decision.** An owner off the bank (> 6 tiles or not on the surface) and out of a trade gives the desk and its partner
up. The status JSON now has `pipeline` (bank owner, couriers, queues): the stuck role was invisible before.

## 2026-11-20: Woodcutters claim trees from a catalog, not sites
**Context.** Woodcutters walked their site's tree list in order, onto stumps and trees others were chopping (the user:
"they mostly wander aimlessly"). Draynor Manor's dead forest walls most of its trees in, so its sites were sized for
25 bots on ~11 cuttable trees. The user: "each bot should call a tree so others don't go for it", "shareable for most
gathering skills", and "find some cuttable, safe trees and assign the bot to them. Sites are less important."
**Decision.** `swarm::claims` (any job's resource claims; Woodcutters, Diggers, Gatherers and Smiths use it) and three
tree tiers generated by web walking: every tree with a walkable side reachable from the spawn at risk ≤ 120 (4996
normal, 212 oak, 76 willow, against 163 trees in 14 sites). A bot claims the nearest free tree, keeps it while it
stands, and web-walks to it when far. The tier keeps the level gate, per-tree capacity and fletching tier.
**Result.** Per bot, over 2 minutes: normal 7.0k xp/h (was 0.5-3k), oak 11.3k (4-6k), willow 14.1k (2-8k); none at 0.
**Reverse.** Restore the old tree_sites in gen-fleet-sites.py and regenerate; claims can stay.

## 2026-11-21: 100k bots on one server: studied, not pursued
**Context.** The user asked what a single server for 100k bots would take. A 3-minute CPU profile of world-0 (484
players) put the cost at ~290 µs of one core per player per tick: ~40 ms of the 139 ms median tick in per-message socket
writes, ~26 ms in server pathfinding, ~15–20 ms in per-observer rescans, ~55 ms in game logic.
**Decision (user).** Written up in `docs/SCALE-100K.md`, not implemented. 100k needs a parallel Rust engine with
in-process bot agents, token logins and content scaled for density; Engine-TS can't get there (one thread, 2,047-player
protocol cap).
**Reverse.** Not a reversal of anything; the TS fixes listed there (write batching, accept bot paths, incremental scans)
remain open on their own merits.

## 2026-11-21: The bot toolkit: planned tools instead of bespoke roles
**Context.** The user: "everything seems kind of bespoke … build a suite of tools that our agents can use to build
hardened bot networks … systems like our web walker, with many actions planned out." In the swarm, only web walking
and `desk.rs` are tools. Getting an item is hand-written about 9 times (fares, tools, knives, bars, coins, runes, food,
the Buyer), and gather and trade loops are copied per job. `exec::Action` and `quest::Do` overlap.
**Decision.** `docs/TOOLKIT.md` has four layers: generated item knowledge, a goal planner (`swarm::errand`: Have,
Deliver, Level, At → a Plan with per-step ticks and success deltas), one runner with one fallback ladder and `STEP`
predicted-vs-actual lines, and roles as data. Every tool must meet the web walker's seven properties before roles
depend on it. It ships in six slices, and each deletes the code it replaces (one system, not parallel ones). Slice 1 is `Gather` for the
fleet's Woodcutter, Digger and Fisher.
**Reverse.** Design only so far. Drop the doc and keep extending roles by hand.

## 2026-11-21: Toolkit slice 1 shipped: one gather loop, typed exec failures, measured yields
**Context.** `docs/TOOLKIT.md` slice 1. The user: "don't worry too much about backwards compatibility."
**Decision.**
- `task::gather` (step + on_fail / on_refused / on_done) replaces fleet.rs's gather_op, failed_loc, resource_loc, the
  Woodcutter/Digger/Fisher tail, and the home-rock bookkeeping in think. Gatherers and Smiths use it too.
- Fleet-wide unreachable marks moved into `claims.rs`.
- `exec::Status::Failed` carries `Fail { why, kind, action }`; `why` is byte-identical, so triage.py still clusters.
- `YIELD` lines per source per minute, and `bots/tools/xph.py` for xp/h by job and site.
- The RC miners stay on army.rs's mine_plan, and the fetch legs (fares, retool, knives, pickaxes) stay in the arm: slices 2 and 4.

**Two bugs the shared loop fixed for every gather job:**
- *Fishers lost their spot.* Rimmington's spot teleports every 280–530 ticks over 8 tiles (content
  `fishing_movement_rimmington_enum`). From the centre, the south tiles are 23 tiles away, out of view. At 15:35 all
  91 fishers stood still, 0 of 91 gaining xp in 30 s, waiting out op_npc's 600 s timeout. This was the old triage
  cluster "op1 npc 325: timed out (visible npcs N)".
  - Fix: gen-fleet-sites.py exports each site's `spots`. The Spot source walks to the nearest unseen tile, and a load
    ends when the spot leaves view.
  - Afterwards: 92 of 93 gaining, and 69 follow trips to 2996,3159 in 6 min.
- *Cutters upstairs.* Four Varrock woodcutters stood upstairs by the knife desk, clicking the trees below, with
  1,300+ timeouts each. Any bot off level 0 now travels down first.

**Result, live (xph.py, median per bot):**

| job | bots | before, 150 s | after, 300 s | zero-xp bots |
|---|---|---|---|---|
| Woodcutter | 103 | 9,682 | 9,286 | 4 → 0 |
| Digger | 45 | 7,531 | 7,129 | 1 → 0 |
| Fisher | 91 | 11,236 | 9,106 | 1 → 0 |

The fishers' "before" window happened to have the spot in view. Their after-window includes a spot move, which the
old code would have spent at 0. Woodcutter and Digger medians are within window noise: iron bank trips swing 150 s
windows by 2–5k.

Not measured: tick time. The YIELD fish counts undercount, because a fish-desk hand-off replaces the op before its
Done, so roughly 1 load per minute is recorded against ~29 desk trades.

**Reverse.** Revert the branch merge. Fail derefs to the old text.

## 2026-11-21: Toolkit design: planner before the step contract, every role as data, the Crafter last
**Context.** The user asked for every toolkit phase to be designed before more is built (`docs/TOOLKIT.md`,
`docs/toolkit/01-08`). This supersedes the 6-slice list in the ADR "The bot toolkit" earlier today.
**Decisions (user).**
1. **Order:** knowledge (2) → item planner (3) → step contract (4) → trade (5) → recipes (6) → supervisor + jobs (7),
   with quests (8) after slice 3. The recommendation had been the step contract first, because the fish YIELD
   undercount shows the executor's Done can be stolen. The design covers that gap:
   - the planner runs on static content-derived costs, tagged per step;
   - it judges progress from World checks, not exec outcomes;
   - it logs ERRAND predicted-vs-actual lines;
   - slice 4 switches it to measured costs after `errand diff`.
2. **`jobs.json` holds everything,** the Crafter, Mule and Cutler included. Slice 7 defines a closed rule language:
   ordered rules over fixed predicates and verbs, `else` required, and tick-exact moves only through a fixed set
   of frame hooks (`on_receive`/`on_window`/`on_frame`). The three unique roles are transcribed in the doc as its
   acceptance cases.
3. **The Crafter moves to desk.rs last,** in its own deploy, kept only if RATE ≤ 8.2 ticks over 30 min.

**Reverse.** Docs only. Re-order by editing `TOOLKIT.md`/`ROADMAP.md`, and append an ADR.

## 2026-11-21: The default kube context is rsarmy
**Context.** The user: "We can set the default context to rsarmy". Kubernetes-native tooling (kubectl plugins, the
`kubectl wait/describe` workflows in the toolkit's control plane) inherits the current context, and the old default
`minikube` is the MTG site.
**Decision.** `kubectl config use-context rsarmy`, and the guard hook now allows `use-context rsarmy` as well as
`minikube`. Every script, tool and plugin still passes `--context rsarmy`, and the hook still requires it, because
starting MTG (`minikube start`) makes `minikube` current again. CLAUDE.md, K8S.md and the checkpoint, deploy,
recreate and status skills now say `rsarmy` is the expected current context.
**Reverse.** `kubectl config use-context minikube`, and revert the hook line and these docs.

## 2026-11-21: The toolkit's control plane is Kubernetes resources
**Context.** The user: "agents are really good at dev-ops and know commands very well, we should try to convert these
problems into well established and solved problems." The `Bot` CRD and its controllers already exist (490 Bots,
status throttled to ≤ 1 per 30 s per bot), and the default context is now `rsarmy`.
**Decision.** `docs/toolkit/control-plane.md`:
- Coarse state becomes Kubernetes resources:
  - Bot conditions (`Ready`/`Progressing`/`Stuck`/`Degraded`) and Events with series aggregation;
  - `Role` CRs, which carry slice 7's rule language, CEL-validated, and replace `jobs.json`;
  - `RoleSet`s with the scale subresource and autoscale targets, which replace the control file's staffing keys;
  - `Site`s as nodes (taints, cordon, drain);
  - Leases for the ~15 singleton roles;
  - a scheduler-shaped, leader-elected staffing controller;
  - one `kubectl rsarmy` plugin pinned to the cluster.
- Ticks, claims, trades and planner runs stay in process.
- Write budget: < 25 API writes/s at full roster, measured, with the world tick unchanged.

The pieces land in slices 3 (conditions, events, plugin), 4, 5 (Leases) and 7 (Roles, RoleSets, Sites, scheduler).
**Reverse.** Docs only so far. Each CRD is additive and can be ignored behind a flag until its slice deletes the
Rust path.

## 2026-11-21: Dead code killed (user: "we need to focus on killing dead code")
**Context.** Before the toolkit rewrite, the user asked to delete dead code. Rule (memory `kill-dead-code`): prove it
dead (no callers, no live use: Bot jobs, control modes, 24 h of logs across the 3 pods), and delete one feature per
commit. Every deletion was user-approved.
**Removed** (about 6,100 lines; all three pods deployed with 0 logouts; the Crafter and combat xp/h are unchanged):
- unreferenced items found by `bots/tools/deadcode.py` (new);
- Duel Arena dueling, the Falador guard pack, and body talisman logistics;
- the RC Ferry, haulers, and the runners' deliver-to-the-crafter loop;
- the fleet Doric pipeline (Gatherers, Questers, kits, the `doric` flag);
- the status TUI (`overseer/tui`, `scripts/show`);
- the fleet Hauler;
- 6 dead routes;
- 64 merged worktrees, 8 abandoned ones, and ~150 merged branches.

**Kept, though it looked dormant:**
- Rescue/Return (the Crafter's talisman safety net: `PANIC: Return desk` lines in 24 h);
- Runner as the RC entry job (Rune Mysteries onboarding);
- the Quartermaster's note intake (couriers ship iron to her);
- the old route graph (224 route links on `swarm-rc` in 24 h).

**Surprise.** `load_roster` parsed the whole file or fell back to an empty roster. Deleting any `Job` variant would
have wiped a pod's roster on its next start. `army::parse_roster` now parses entry by entry and re-maps deleted jobs.
It was checked against all three live rosters (518/518/517 entries, 1 re-mapped).
**Reverse.** git history. Each feature is its own commit.

## 2026-11-22: npc attack reach and walls are generated from content
**Decision.** `bots/tools/gen-danger-npcs.py` now gives every npc that hunts, has an attack handler or walls its tile
three more fields: `reach` (config `attackrange` when it has an `ai_applayer2` handler under its name or `_<category>`,
else 1), `size`, and `wall` (blockwalk=all + moverestrict=nomove). The hand-picked lists they replace are deleted:
events.rs `NPC_CASTERS` (the gatherers' flee reads `reach + size - 1 + 1`), and webwalk graph.rs `WALL_NPCS` (any
hostile spawn whose npc is a wall). gen-fleet-sites.py imports the same module: danger.json's spawn reach and the site
filter are at least `wanderrange + reach + size - 1` (`spawn_reach`). RENDER_VERSION 12.
**Surprises.**
- `~npc_cast_spell(spell, 4)`: the 4 is the attack speed, not a range. Dark wizards cast from attackrange 5.
- The "stray one-line diff" from gen-webwalk.sh wasn't randomness. danger-npcs.json took its ids from danger.json,
  and gen-fleet-sites.py had changed those (84767a4) without regenerating it. The key set now comes from content alone,
  and the config walk is sorted.
- 68 npc types reach past 2, but the casters next to work sites were already 16 tiles off (ranged hunters get
  DANGER_R). The 43 trees dropped (39 normal, 2 oak, 2 willow) are next to size-2 melee npcs (giant rats, brown and
  dark bears), whose footprint reaches one tile further.
**Open.** Walls only come from hostile spawns (danger.json). Gertrude's kittens (767) and the grail realm's titan (221)
wall tiles but don't hunt, so they aren't walled yet.

## 2026-11-22: Triage windows start at the pod's last reload; the state tools stream into the pods
**Context.** In one cycle the watchdog briefed 5 incidents, and all 5 came from before the pod's last hot reload. It also
read the stale host `.tui` once. It filtered by epochs and log line numbers by hand and got them wrong.
**Decision.**
- `triage.py` defaults to the window since each pod's last restart, which is the last `army up` / `hot reload: resumed`
  line. It prints that window and the pod clock.
- `fixes.py check` bases its verdict on `regressed-since-reload`, counted from the later of live + grace and the reload +
  3 min. The lifetime count is printed for information only.
- `triage.py --deaths` / `--completes N` replace hand greps.
- `bots/tools/podrun.py` streams this checkout's tools and the git commit graph into each swarm pod, so a tool change
  needs no image deploy. It refuses to fall back to the host `.tui`.
**Surprise.** Entries filed just after a deploy stayed NOT-LIVE until the next deploy. The pods have no git, so
`committed()` fell back to the entry's ledger time, and that time came after the reload. Liveness is now ancestry of
the `army up … sha` running binary.

## 2026-11-22: Smiths deliver the armour book themselves (user decision)
Flint's supply_in (taking from Smiths at the hub), supply_out round trips (~243 ticks per item) and shop buys left the hub
unattended and Smiths timed out (74 open orders, 6 filled). Now a Smith that finishes a claimed ware walks to the Steel that
ordered it (`supply::deliver_plan`) and trades it as a ToPartner desk owner (`supply_out:<deliverer>`, one per deliverer,
`supply::deliver_serve`), the same machinery the Buyer uses for its shop buys. A Steel in a quest pocket/box or off the
surface is not deliverable; the Smith keeps the ware. Claims shrink as wares leave the pack, and a Smith holding a ware that
fills an open order re-claims it after a hot reload. `supply_in` and its diagnostics are deleted.

## 2026-11-22: Couriers carry the armour book; Smiths are furnace or anvil, never both (user decisions)
"Keep the smiths in place and use couriers instead", then "a smith should either be a furnace or anvil variant, never both".
Supersedes the entry above: Smiths no longer deliver. An anvil Smith at the Varrock west anvils hands finished wares to the
armour courier stationed there (`ware_in`, a ToOwner desk, one trade moves up to the courier's free slots less 7), and the
courier (a Carrier that is not the iron shipper) delivers batches with `deliver_plan`/`deliver_serve`, teleporting from a
Varrock/Lumbridge/Falador rune kit when its pack has room for one. Roles are fixed per Smith (`Member.anvil`, assigned once at
Smithing 15+ by `assign_smith_roles`: the highest levels take the anvils, at most half, the number from the open book's bar
demand against the bars made). Furnace Smiths smelt and bank bars at Falador; bars cross by courier (bar run: the courier
registers on the existing `bar_out` desk as a Steel does, then hands them out at `bar_anvil`). Bronze Smiths only smelt now.
Orders are recomputed from the bars one Smith holds or banks (not what a recipe could make); a finished piece of a higher tier
than the recomputed order still fills it; "order filled" is logged only when the Steel owns the ware or better.
Known gaps: the courier at Varrock never serves Steels west of White Wolf Mountain (`WEST_OF`); `fleet_dead_nodes` and
`fleet_retool` tests fail on main independent of this change.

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
*/30 * * * * cd /home/mvb/rsarmy && PATH=/usr/local/bin:/usr/bin:/bin:/home/mvb/.local/bin /usr/bin/flock -n /home/mvb/.local/state/rsarmy/board-poster.lock /usr/bin/python3 bots/tools/board-poster.py >> /home/mvb/.local/state/rsarmy/board-poster.log 2>&1
*/10 * * * * cd /home/mvb/rsarmy && PATH=/usr/local/bin:/usr/bin:/bin:/home/mvb/.local/bin scripts/works-sync.sh >> /home/mvb/.local/state/rsarmy/works-sync.log 2>&1
5-59/10 * * * * cd /home/mvb/rsarmy && PATH=/usr/local/bin:/usr/bin:/bin:/home/mvb/.local/bin /usr/bin/flock -n /home/mvb/.local/state/rsarmy/steward.lock scripts/steward-run.sh >> /home/mvb/.local/state/rsarmy/steward.log 2>&1
*/10 * * * * cd /home/mvb/rsarmy && /usr/bin/python3 bots/tools/site_push.py chronicle >> /home/mvb/.local/state/rsarmy/site-push.log 2>&1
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
