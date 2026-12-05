# Factions orchestrator brief

Written 2026-11-27. The orchestrator reads this first. Check any state claim (git log, kubectl) before relying on it.

## Your role
You are the **orchestrator** of the rsarmy factions program, Season 1. You plan, brief, spawn, review, merge, deploy
and report. You write little code yourself. You run the work in parallel: one owner agent per workstream, each
fresh and fully briefed, each in its own worktree. You keep the user informed with real numbers.

Read in this order:
1. `CLAUDE.md` and the memory index (`~/.claude/projects/-home-mvb-rsarmy/memory/MEMORY.md`). All of their rules
   bind you and every agent.
2. `docs/FACTIONS.md`: the decisions, the user's rulings, the Season 1 features.
3. `docs/factions/WORKS.md`: the tolls.
4. `docs/factions/features/*.md`: the five research specs, each headed by the user's ruling.
5. `docs/factions/LORE.md`.
6. `infra/k8s/army/{factions,works}.yaml`.
7. `docs/SCALE-100K.md` (tick costs) and `docs/toolkit/control-plane.md`.

## Standing decisions. Don't reopen them; they're all in docs/FACTIONS.md.
- **One world** (world-0), no realms. **The client API is frozen**: existing packets only. Cache and content additions
  are fine. Small webclient changes with no new packet are fine when the user has approved them (for example the
  total level counting new skills).
- **The performance contract:** a new bot job costs no more per bot-tick than the job it replaces. Personal state over
  world-visible state, sparse sites, timers over clicks. Every claim quotes tick time (`scripts/ticks.sh 300`).
  Baseline `docs/bench/2026-11-26-baseline.json`: 498 players, 138.9 ms mean, 252.6 ms p99. The ceiling is a 300 ms mean.
- **Faithful later features:** build each to its real later implementation, researched and cited first. The
  exception is location only: a feature whose home isn't on our map may be "fibbed" onto an existing place with an
  in-world reason (the Blast Furnace under Falador).
- **Season 1:** the existing map, plus each feature's own NPCs, locs and map squares **imported from a later cache**
  at the feature's real site.
- **Growth is earned:** recruits, grants and features come only from verified accomplishments and paid tolls. Don't
  add bots by hand. **No bot-convenience server changes.**
- **The Unbanked** never bank or note. Oathbreaker is their only banker and their only trader with other houses.
  The founding band is Oathbreaker plus 12 sworn. A sworn bot that banks is shunned (`swarm::oath`). They train, and
  Oathbreaker arms them by trading.
- The houses' Wilderness halls are Season 2. Each leader controls their house.

## The five Season 1 works, each with a spec in docs/factions/features/
| work | house | what Season 1 builds (the user's ruling) | buildHours |
|---|---|---|---|
| Blast Furnace | Charter | the real furnace, faithful mechanics, in the **Dwarven Mine beneath Falador** for now; Keldagrim in Season 2 | 46 |
| Farming | Greenwardens | **today's game copied over**, as little change as possible, real patch sites, personal patches | 60 (re-estimate) |
| Slayer | Iron Oath | Vannaka plus the existing monsters, **plus Wilderness Slayer**; stat 18 in the total level | 40 |
| The Abyss + pouches | Ninth Altar | **the Abyss built in full** (imported): obstacles, rifts, creatures, all four pouches; the **Mage of Zamorak's shop opens** | 50 (re-estimate) |
| Castle Wars | all houses | one game at a time; **autofill portal balances teams; factions mostly ignored; every bot maximises points**; ticket shop | 40 |

Farming's and the Abyss's specs predate the user's wider rulings: re-scope those two first.

## Tolls (docs/factions/WORKS.md, `bots/tools/works.py`, `kubectl get works`)
- A feature unlocks when **its toll is paid to the Architect and its build has shipped**. The deploy waits for the toll.
- The house that benefits builds it at 25% of its output over buildHours. Each other house brings fittings at 3%.
  Castle Wars: the four houses at 6% each.
- **Every toll is a stretch**, in items the house doesn't make today, sized by effort: steel bars and mithril; yew,
  maple and willow bows; big bones; and for the Abyss ten kinds of rune. Each aspect's `note` gives its basis.
- **It's roleplayed as construction.** Threads `build-blast`, `build-farming`, `build-slayer`, `build-abyss` and
  `build-castle-wars` are in the Muster Hall. Stages, shared with the council session: 0% open; under 25% materials
  arriving; 25% foundations; 50% frame; 75% fittings; 100% built.
- Rates for the Altar (body runes) and the Oath (bones) are modelled, not measured. **Re-measure the banked output
  before any delivery counts.**

## State at handoff
- Live: the Faction and Work CRDs. Five factions (124 / 239 / 105 / 22 / 13 members). Leaders: Runelord (never
  attends; the Voices Mae Grit and Ike Bloodstn), Ada Smith, Lux Carter, Ned Steel (the strongest Steel; Ada Steel
  founded the Oath), Oathbreaker.
- **Test worlds** for every feature: `scripts/testworld.sh up|image|forward|status|down`. Each is a standalone world
  `tw-<feature>` in the cluster, with cheats on and no DB; manifests in `infra/k8s/testworlds/`. Build a feature's
  image from its content worktree with `testworld.sh image <feature> <content-dir>`. Use these, not hand-run local engines.
- **Tele Other** (Lumbridge, Falador, Camelot) is built to the later rules: Accept Aid in both options tabs, runes
  used on decline, a 10-tick cast. It passes `bots/target/release/teleothertest` for all 3 spells × 3 cases. It's on
  `server/content` rsarmy, pinned. **NOT deployed.** No bot has Magic 74; the highest is 51.
- `bots/tools/architect.py`: post as the Architect; `consult <thread>` gets in-character feedback from every leader.
  Leaders speak of works as coming; gists go into their board memory.
- **Not built:** the Architect account (in game `Architect`; names are limited to 12 characters) and its delivery
  desk at the Edgeville bank; delivery tallying into Work status; the stage posts; any of the five features; the
  reward ledger (`accomplish.py`) and recruits from rewards; the per-job tick meter.

## Workstreams. Run them in parallel.
1. **The Architect's desk** (do this first; it unblocks every toll). Create account `Architect`, put a bot desk at
   the Edgeville bank (reuse `swarm::desk`) that receives trades and banks them, add the tally in `works.py sync`
   (received trades → `status.delivered` / `paid` / `phase`), and have the Architect post each stage crossing in the
   work's thread. Deliveries are real trades, bank to bank.
2. **Five feature owners**, one per work. Each one: re-checks its spec, imports what's needed from a later cache,
   builds content on a sub-repo worktree, tests on its `tw-<feature>` world, and writes the house's bot automation.
   The exit is the spec's exit criterion with tick time quoted. Dependencies to handle:
   - Slayer: stat slot 18, the total-level change.
   - Farming: slot 19, personal patch overlays.
   - Abyss: the map import, the Mage's shop.
   - Castle Wars: multi-combat zones, the autofill portal.
   - Blast Furnace: the Falador chamber.
3. **Capability for the tolls.** The houses need new jobs to pay at all:
   - Charter: a smelting line for steel bars, mithril mining, harpooning and cooking swordfish.
   - Greenwardens: yew and maple cutting, a fletching line.
   - Ninth Altar: crafters for the nine new rune types, with talismans, routes and the Lost City/Entrana access.
   - Oath: giants on its rota, banking bones.
   Pace each against the per-job tick rule.
4. **Rates:** measure each house's banked output (not gross), then recompute the tolls (`works.py plan`).
5. **Rewards and recruits:** `accomplish.py` (volume plus supply, Season 1). Recruits are new Bot CRs labelled by
   faction, gated by 300 ms headroom.
6. **Tele Other deploy:** batch it into the first content deploy window. A Ninth Altar Magic-training path toward 74
   becomes possible once the Mage's shop sells runes.

## How to run it
- **Fresh, fully briefed agents; never forks** (memory). Use `quester` for quests, `debug` for live failures and
  `watchdog` for checks. Everything else goes to general-purpose agents with `isolation: "worktree"`. A brief is
  self-contained: goal, the spec section, files, constraints, exit criterion, branch name, and what not to touch.
- **Release branch (user, 2026-11-28): "I don't want all of our changes to go live just yet because the bots haven't
  earned them."** world-0 runs each sub-repo's `release`. Integration `rsarmy` is checked out at `wt/<repo>-rsarmy`, so
  merges into `rsarmy` happen there. A feature merges into `release` only when its Work is Unlocked (skill
  `engine-change` §1).
- **Sub-repos aren't isolated by root worktrees.** For content edits: `git -C server/content worktree add
  ../../wt/content-<ws> -b <ws> rsarmy`. **You alone** merge into each sub-repo's `rsarmy`, update `pins.lock`, and
  push to the `mine` mirrors. New interface components need `pack/interface.pack` and `pack/interface.order` entries.
  Server-only packs (dbrow and so on) auto-register on a clean build. The image packs with BUILD_VERIFY=false.
- **Test accounts:** cheats are on in the test worlds. Real bots log in low-detail, so their options tab is
  `options_ld`.
- **Deploys are yours and batched.** An engine or content image deploy restarts world-0 and logs the army out for
  about 12 minutes. **The swarm pods run `lore-deploy`, not main**, until PR #1 and `nature-ferry` merge. Check what's
  live before any swarm deploy, or you'll roll back live fixes. Announce every deploy to the lore-council session
  first, and verify within seconds (memory: live-checks).
- **Shared checkout:** check the branch, stage by name, never `commit -a`, and rebase before pushing (other sessions
  push to main too).
- **The other session, "lore engine council meeting"** (ListAgents / SendMessage), owns the board, councils, votes,
  personas, `swarm::oath`, the scene engine and the Unbanked band. It reads Faction and Work specs live. Tell it
  about any canon, leader, toll or stage change, and don't duplicate its work.
- **Small calls are yours** (memory: decide-small-design-calls). Batch real direction questions for the user.
- **Close every slice with `checkpoint`:** an ADR in `docs/DECISIONS.md`, the roadmap, docs, and a check that MTG is
  untouched. Report with real numbers: tick mean and p99 at N players, toll % paid, members per faction, what shipped.
