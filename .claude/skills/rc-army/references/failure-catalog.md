# The failure catalog (hit live 2026-11-14)

Moved verbatim from SKILL.md. Read before touching the army code.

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
