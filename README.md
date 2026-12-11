# rsarmy: autonomous agents backed by LLMs, not run by them

rsarmy runs 500+ autonomous agents on a self-hosted RuneScape 2 emulator. The agents are backed by
LLMs but not run by them: each one is deterministic Rust code with no model in its loop, and a separate set of LLM
coding agents writes, triages and fixes that code with little human input. The game is the testbed: a live, stateful
world where hundreds of autonomous actors interact, break in new ways every hour, and can be measured to the tick.

The idea of automating the game at full scale came from Max Bittker's talk
[RuneScape Bench: MMOs for Agents](https://www.youtube.com/watch?v=cNm4zyUtWj0), which uses RuneScape as a benchmark
for LLM agents ([RuneBench](https://maxbittker.github.io/runebench/)).

Everything here was built through Claude Code sessions. The owner sets direction and the guardrails; LLM coding
agents write, test, merge and deploy the code. Of 1,506 non-merge commits from Nov 14 to Dec 10, 2026, 1,498 carry an AI co-author
trailer.

**Scope:** the agents only ever connect to this project's own private server, running locally. Never to Jagex's servers
or anyone else's.

| | |
|---|---|
| Agents | 500+, in 23 job types (miners, couriers, crafters, fishers, smiths, fighters, questers, ...) |
| Code | about 61k lines of Rust (the agents), 17k lines of Python tooling, 805 Rust unit tests |
| History | 1,967 commits in 27 days, 461 of them merges |
| Server load | 1,000 headless clients use 136 ms of the 600 ms tick (36%) |
| Best pipeline | runecrafting at 171.2k xp/h measured, 98.6% of its modelled ceiling |
| Repair loop | every 30 minutes, around the clock |

## What the agents do

Each agent is a game account with a job. The 23 jobs fall into a few families, and most of the interesting behaviour
comes from agents depending on each other rather than from any one of them:

- **Gatherers and crafters.** Woodcutters, miners, fishers and thieves collect raw materials; smiths, cooks and
  runecrafters turn them into products and levels.
- **Logistics.** Couriers, bank ferries and mules move items between those groups. Several jobs are desks: an agent
  stands at a bank, range or altar and trades with whoever arrives, such as the Quartermaster, which hands out quest
  kits, the treasury, which pays for purchases, and a buyer that shops for whatever the demand book asks for.
- **Pipelines.** The runecrafting line is the best example: miners mine essence, couriers and ferries carry it across
  the map as bank notes, and one crafter turns it into runes by trade. Its throughput is measured against a model of
  the best it could do.
- **Travel.** A shared route planner covers walking, doors, stairs, boats and teleport spells. Every trip comes with a
  tick estimate and a risk score, so a weak agent avoids dangerous ground instead of dying on it.
- **Quests and combat.** A generic quester runs quests from short per-quest specs, and a second runner is
  learning to work from a quest graph compiled straight from the game's content scripts.
  Fighters train by duelling each other, and supply agents keep them stocked.
- **Factions.** Agents are grouped into five factions, the start of a game layer in which factions earn new recruits
  for accomplishments checked against game state, instead of the agent count being raised by hand.

The army site shows all of it live: a spectator map, the factions' houses, the incident list and recorded scenes.

## The same idea outside a game: autonomous end-to-end testing

The whole system is analogous to end-to-end testing. The agents act like end-to-end tests that never stop running:
each job drives real features of the live server (walking, doors, boats, trading, banking, quests, combat), and every
time a job breaks, the failure is recorded with the job, the place and the last log line. The repair loop then fixes
the functionality where it broke and checks the fix against what the live system does afterwards.

This project points that loop at generating and hardening those end-to-end cases, so most fixes land in the agents'
own code. The same loop could be pointed at a real application's live behaviour instead, where a failure would become a
work item for a bug in that application. The mapping:

| rsarmy | A real application |
|---|---|
| Agents playing jobs on the live server | Autonomous end-to-end tests against a live or staging system |
| Incident clusters ranked by severity and agents affected | Bug reports grouped by root cause and users affected |
| Watchdog briefs with job, place and newest log line | Work items that arrive with reproduction context |
| Fix ledger checked against later live activity | Fixes verified by the same tests in production, not only by unit tests |

## How it fits together

```mermaid
flowchart LR
  subgraph K8s["Kubernetes (one minikube profile on one desktop)"]
    direction LR
    subgraph Server["Game server (LostCity Engine-TS, rev 274)"]
      W["World 0<br/>600 ms tick"] --- L["Login / friend / logger"] --- DB[("MariaDB")]
    end
    subgraph Swarm["Agent swarm (Rust, tokio)"]
      S1["swarm: fleet, fighters, supply"]
      S2["swarm-rc: runecrafting"]
      S3["swarm-wood: woodcutting"]
      WW["webwalk: route planner"]
    end
    Site["Army site: spectate, incidents, agents"]
  end
  S1 & S2 & S3 -- "rev-274 TCP protocol" --> W
  S1 & S2 & S3 --> WW
  Agents["LLM coding agents (Claude Code)<br/>watchdog / debug / quester"] -- "logs, state, metrics" --> Swarm
  Agents -- "commit, test, merge, hot deploy" --> Swarm
  Owner["Owner"] -. "direction, approvals" .-> Agents
```

- **Server.** An upstream LostCity engine (TypeScript) and its content scripts, on our own branches so we can change
  game rules, add admin hooks and measure every phase of the tick. One world holds at most 2,047 players, a protocol
  limit.
- **Agents.** Headless protocol clients in Rust: RSA and ISAAC login, the rev-274 packets, and only as much world model as
  decisions need. No rendering. Each agent is a deterministic state machine, with no model
  calls in the game loop. LLMs work on the agents' code and on the fleet's failures, never inside an agent's tick.
- **Agents as Kubernetes resources.** Each account is a `Bot` custom resource with a job, a group and a status. Group
  processes act as controllers for their slice of the fleet, so one group can be redeployed without touching the
  others.
- **Deploys without logouts.** A keeper sidecar holds the agents' sockets and cipher state while the agent binary is
  replaced, so a code change reaches hundreds of live agents without logging them out. The server drops any client
  that is silent for 100 ticks, so without this every deploy would be a mass outage.

Details: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/BOTS.md](docs/BOTS.md), [docs/K8S.md](docs/K8S.md).

## The repair loop

```mermaid
flowchart LR
  Clock["Every 30 min"] --> Gate["triage-gate.py<br/>(script, no LLM)"]
  Gate -- "new or growing<br/>clusters only" --> WD["Watchdog agent<br/>read-only, at most 5 briefs"]
  WD --> DBG["Debug / quester agents<br/>own worktree each, at most 3"]
  DBG --> Ship["Unit tests, merge,<br/>hot deploy"]
  Ship --> Ledger["Fix ledger<br/>expected effect, in checkable terms"]
  Ship --> Fleet["Live fleet"]
  Fleet -- "incidents since<br/>each pod's last reload" --> Gate
  Ledger -- "fixes.py check:<br/>confirmed / regressed / stale" --> Gate
```

Each cycle is run like a sprint against a backlog:

1. **Rank.** `bots/tools/triage.py` groups every incident since each pod's last deploy by job, failure class and place,
   and ranks the clusters by severity times agents affected. One root cause usually shows up as several classes on the
   same agents (no path, then repeated failures, then a relog), so the coding agents debug the headline class, not the tail.
2. **Gate.** A script decides whether anything is new or growing. Quiet cycles cost no model tokens.
3. **Brief.** A small, read-only watchdog agent turns the top clusters into at most five briefs. Each brief carries
   the job, place, agents, newest log line and any earlier fix it might be a regression of, so a debugger can start cold.
4. **Fix.** Mid-tier debug agents (quest work goes to a quester) each take one brief in their own git worktree,
   find the cause, write the fix and a test, merge and hot-deploy. They do not validate live.
5. **Verify later.** Each fix files a ledger entry with a falsifiable expectation, for example "Steels reach stage 2 of
   the quest". Later cycles mark it confirmed (an hour of clean activity in scope), regressed (the same failure class
   in the same scope after the deploy) or stale. Regressions come back as briefs.

Verification is deferred and statistical on purpose: fixes are checked against what the live fleet does afterwards,
not against a test the fixing agent wrote. Details: [the triage skill](.claude/skills/triage/SKILL.md).

## Guardrails

The coding agents have real access to a machine that runs other things, so the limits are enforced by code before a
command runs, not by asking agents to be careful.

- **Cluster isolation hook.** The same host runs an unrelated Kubernetes cluster for another project.
  [`guard-cluster.py`](.claude/hooks/guard-cluster.py) runs before every shell command and blocks any `minikube`,
  `kubectl` or `docker` call that could reach it: no command without an explicit target profile or context, no
  profile switches, no `--all`/`--purge`, no destructive docker verbs on the other cluster's objects. It has its own
  tests, and the swarm's Kubernetes client refuses to use the current context at all.
- **Spend hook.** [`guard-agent.py`](.claude/hooks/guard-agent.py) checks every subagent launch: no forks (a fork
  re-reads its parent's whole context on every turn), an explicit cheap model unless the agent type pins its own, and
  the most expensive models either denied or held for the owner's approval.
- **Narrow roles.** The watchdog is read-only. Debug agents work in their own worktree and take one brief each. A host
  lock allows one deploy at a time, after three agents once redeployed the same pod within minutes during an outage.
- **Release gating.** The server's sub-repos keep a `release` branch, which is what the live world runs. A feature
  reaches it only once the agents have earned it in play. The owner still approves anything public, any force-push to main and any spending.

## When things go wrong: a boxed-in agent

On Dec 9, 2026, a fleet agent with 10 hitpoints, Nia Cooper, stood in a pocket on White Wolf Mountain for a day and a half.
Every route out, to any goal, was refused as too dangerous for her ("exposed 483 > 330"). She had most likely fled a
random-event NPC into the pocket. Waiting could not clear it, and no alarm treated an agent that was safe but going
nowhere as stuck.

The fix shipped on Dec 10 and covers the class, not the one agent:

- **Boxed-in dash.** A fleet agent on the ground whose every trip has been refused for 10 minutes gets one trip to the
  nearest safe bank with its risk cap lifted. Danger still weighs on the route, so it takes the least exposed way out.
  One dash per agent per hour.
- **Flee into open ground.** When an agent flees an NPC, it now prefers a tile it can leave again.
- **A hold for every job.** An agent with no safe route waits and replans instead of counting failures toward a relog.
  Before, only three jobs had that.
- **No relog loops on a blocked tile.** An action that keeps timing out on the agent's own tile now steps off and skips
  it.

Deaths on the way out are accepted by design: an agent that dies respawns on its home side of the map, and the fleet
recovers it. The full recovery playbook, including random-event teleports from 37 landing spots, is in
[docs/RECOVERY.md](docs/RECOVERY.md).

## Results

- **Throughput.** The runecrafting pipeline (miners, couriers and bank ferries feeding one crafter by trade) went from
  21k xp/h on its first day to 171.2k xp/h, 98.6% of its modelled ceiling ([docs/XPH.md](docs/XPH.md)). The crafter's
  ceiling is set by its cycle: 6,000 ticks an hour ÷ ticks per cycle × 27 essence × 7.5 xp.
  - **Nov 14:** the pipeline works end to end, at 21k xp/h on air runes.
  - **Nov 16:** body runes at 149k xp/h over 15 minutes with 36 ferries, most cycles at 8 ticks, against an 8-tick
    ceiling of 151.9k.
  - **Nov 24:** xp/h fell from 140k to 107k as the ferry count slid from 30 to 22 over two days. The owner caught it, not
    the loop. The cause was a talisman rescue that turned ferries back into miners, and three fixes shipped the same
    afternoon. No measured recovery figure was recorded.
  - **Nov 30:** the crafter ran at about 122k over an hour, 80% of the 8-tick ceiling. That night it started sending its
    altar click in the same batch as its trade confirm, so it crafts in the tick the trade completes. The cycle went from
    8 ticks to 7, which raises the ceiling to 173.6k.
  - **Right after:** 171.2k xp/h over 10 minutes, with 174 of 180 cycles at 7 ticks. On Dec 2 and 3 it held 172k to 174k
    outside the short dips after deploys.
- **Server headroom.** With 1,000 clustered idle clients in one view, world 0's tick averages 136 ms (36% of the 600 ms
  budget) and never runs over. About 80% of that is player-info encoding, so the 2,047-player cap, not tick time, limits
  one world ([docs/bench](docs/bench/2026-11-14-tick.md)).
- **The loop took over the routine work.** In the first three days of scheduled cycles (Nov 22 to 25), 68% of commits
  came from the mid tier, which had written none before. Commits that cite an owner decision fell from about one in
  ten to about one in a hundred. <!-- check: from the paper's history analysis and a re-count; regexes differ slightly -->
- **It kept growing, and the loop caught what broke.** Job types went from 7 to 23 in four days (Nov 16 to 20). Rust
  unit tests went from 8 to 805 (Nov 16 to Dec 10), and the count never dropped at any sampled date. Rust source files
  went from 30 to 141. Regressions did happen: by Nov 28 the fix ledger held 122 fixes confirmed against live play and
  16 flagged as regressed (several of them falsely), and each regression went back into the loop as a brief.

## Lessons

- **Measure before you optimize.** The first tick benchmark showed the server had room for far more agents than
  expected, and where the time actually went. Every efficiency claim in this repo quotes tick time at N agents.
- **Ship, then verify against the live system.** A fixing agent's own test proves little. A written expectation that a
  later, independent check can falsify catches regressions and false "fixed" claims.
- **Anchor every observation to the last deploy.** An early watchdog briefed five incidents that were two days old
  because it read a stale copy of the state. The tools now read inside the pods and count from each pod's last reload.
- **Context is the cost.** Over Nov 14 to 29 the coding agents wrote about 67M output tokens but read about 19B cached tokens:
  long-lived sessions re-read their history every turn. Short sessions, typed agents with short briefs and a
  script-first gate cut that. <!-- check: token figures are from session measurements, not from git -->
- **Limit work in progress.** By late November, 106 branches had merged but none of five builds had been released,
  because 11 workstreams were open at once. The rule now is at most two, each finished (merged, live, verified) before
  the next starts.
- **Fix the class, not the incident.** One root cause shows up as several failure classes on several agents. The boxed-in
  agent above became four changes that apply to every job.

## Repository map

```
bots/        Rust workspace: rs-proto (protocol) and swarm (the agents); tools/ for triage, fixes, guides, recording
infra/       Dockerfiles and kustomize manifests for the cluster
overseer/    the army site (web/) and an always-on overseer agent (agent/)
scripts/     bootstrap, deploy (up.sh, swarm.sh), status, benchmarks
docs/        architecture, roadmap, decisions (ADR log), recovery, curriculum, benchmarks
.claude/     skills, agent definitions and the guard hooks
server/      upstream LostCity repos, cloned by scripts/bootstrap.sh (not in this repo)
```

To work on it, start with [CLAUDE.md](CLAUDE.md) and [docs/ROADMAP.md](docs/ROADMAP.md). `scripts/bootstrap.sh`
clones the pinned upstream server sources; the agents build with `cargo build` in `bots/`.
