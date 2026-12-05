---
name: triage
description: Find, rank and debug what's going wrong across every rcarmy job (RC army, fleet, Steels, quests, couriers, Buyer, desks) with one automated loop. triage.py groups every incident by job × class × place and writes debug briefs, fixes.py records each shipped fix and checks it live, and the watchdog / debug / quester agents run the loop on cheap models. Use it whenever the user asks "what's broken", "what's stuck", "why is <bot> idle / looping / relogging / dying", "check on the bots", "did the fix work", "triage", "debug <job>", or before spawning any debugging agent.
---

# Triage: one loop for every job

**Ship, then verify.** Agents that change code don't validate live: they ship once unit tests pass and record the
expected effect in the fix ledger. A cheap watchdog compares live incidents with the ledger, and cheap debuggers take
each miss (user, 2026-11-19). Everything reads what rcarmy already records: the metrics events and snapshots
(`scripts/q`), `quest-stuck.jsonl`, `rcarmy.json` and `rcarmy-control.json`, in each swarm pod's state (`/app/.tui`).

## Tools
```
bots/tools/triage.py                      # since each pod's last reload: incidents → clusters, ranked by severity × bots
bots/tools/triage.py --brief 3            # + debug briefs: newest example and that bot's last 8 events
bots/tools/triage.py --deaths --completes 120   # deaths since the reload (job, place, nearest npc, respawned) + Steel COMPLETEs per quest
bots/tools/triage.py --job Fisher --since 30 | --bot Flint | --class relog-loop | --json
bots/tools/triage.py --since 1015 --until 780   # replay a past window (an explicit --since replaces the reload window)
bots/tools/idle.py [--min 60] [--json]    # whole-army census: producing / idle-online / offline / paused / standing, per job and pod, top 15 longest
bots/tools/fixes.py add --scope job:Buyer|quest:<id>|bot:<Name> --sha <sha> --class <class> --expect "<checkable>" --by <agent>
bots/tools/fixes.py add … --at X,Z[,R]    # a fix for a place: any bad incident near it is a regression
bots/tools/fixes.py add … --match REGEX   # only incidents whose line matches count (one desk, one quest step, one npc):
                                          #   use it whenever scope × class also covers unrelated failures (audit F11)
bots/tools/fixes.py check                 # REGRESSED (+ brief) / CONFIRMED / PENDING / STALE / NOT-LIVE per open fix;
                                          #   regressed-since-reload: N (the verdict) apart from the lifetime count
bots/tools/fixes.py close <sha> --verdict confirmed|regressed|superseded
bots/tools/quest-stuck.py --quest <id>    # the quester's STUCK reports, with stage and step (quest skill)
scripts/rcarmy-health.py                  # one line: OK or ALERT (army down, stale status, crafter idle, …)
```
**The window is the pod's last reload, never a hand filter.** Each pod's section prints `since reload at <epoch>
(<N> min ago)` and its clock, and each cluster prints `newest <epoch> / now <epoch>`. Don't filter by epoch, `date` or log
line number, and don't read `.tui` yourself: the tools stream this checkout's code into each pod (`bots/tools/podrun.py`;
no image deploy for a tool change) and refuse to fall back to the host's stale `.tui` (`RSARMY_LOCAL=1` forces it, replays
only). A pod that prints `QUIET:` reloaded under 3 min ago: its empty list is not health.
Suppressed by design: paused bots, the 3 minutes after a deploy's resume or an army start (relogs and logins), and everything when the
status file is stale (triage prints `ARMY DOWN` and nothing else). Not suppressed: `login-down` (rcarmy's pod-level alarm), and
`login-timeout` once ≥ 5 bots hit it in one quiet period (a pod-wide outage, not reload noise: 504 bots for 13 min, 2026-11-28).
One root usually shows as several classes on the same bots (no path → too many failures → relog → login failed).
triage clusters them; **debug the headline class, not the tail.**

Reading `idle.py`: "unproductive" = idle-online + offline for >= --min minutes; paused and standing (desk) bots are counted
but exempt. Group the longest bots by job and state: one root cause per group, not one per bot. The gate prints
`GROWING idle: a -> b bots unproductive (...)` / `NEW idle: ...` when the total rises by max(3, 10%) or a bot is newly
>60 min offline/idle (triage clusters never show idle bots spread over many places).

## Classes: severity, and the first check (defined in triage.py `CLASSES`)
| class | sev | first check |
|---|---|---|
| login-down | 5 | the pod's `LOGIN DOWN: <n> waiting, 0 ok in <s> s, last: <err>` (swarm::login_watch): the login server or world, not the bots. `rsarmy-status`; it ends with `LOGIN UP after <s> s` |
| supply-lost | 5 | the Buyer's tripwire line: exec, main_if, last msgs (supply.rs) |
| death | 5 | `triage.py --deaths`; site and nearest npc; danger caps (webwalk skill) and food (quest/survive.rs) |
| recover-help | 5 | position and level: a floor or pocket recovery.rs doesn't know (`docs/RECOVERY.md`) |
| panic | 4 | `PANIC (<msg>); restarting the bot`: the panic text and `RUST_BACKTRACE` in the rcarmy container log |
| relog-loop | 4 | the "last:" failure inside it is the real class; a relog fixes nothing that's positional |
| wedged | 4 | the exec step that never ends (exec.rs deadline) |
| slayer-stuck | 4 | a Slayer Steel's task with no proven pen that Turael won't change, or his refusal: a bug by construction (`slayer.rs` `tests::every_task_has_a_way_out`); prove or fix the task's pen in `slayer::PENS`/`PROVEN`. Its SLAYER lines (`ASSIGNED`, `TURAEL`, `DIED on`, `TASK COMPLETE`) are in the same event stream |
| slayer-unsafe | 2 | the task's pen has no safe route at the bot's caps; the bot swaps the task at Turael (if he takes it). Render the route (webwalk skill) |
| quest-stuck, livelock | 3 | quest skill: `quest-stuck.py` and `.claude/skills/quest/failures.md` |
| ping-pong | 3 | last 6+ TRAVEL trips in 15 min alternate A>B, B>A (tiles within 3); a no-progress bot that matches shows as this. Cause is a decision loop (two targets, gate vs spawn), not a path: read the step that picks the goal |
| trade-watchdog | 3 | which side stopped running its desk code (tick-perfect skill; log both sides of the window) |
| ui-stuck, dialogue | 2 | the interface id and the step that opened it |
| desk-fail | 2 | the desk's RATE lines and the partner's position (desk.rs) |
| path, path-unsafe | 2 | `bots/target/release/webwalk route A B` with the bot's caps (webwalk skill); a missing transport, fare or cap |
| login-timeout | 2 | `login timed out after 30 s` / `read login response: … end of file`: many bots at once is an outage (see login-down) |
| bank, shop | 1–2 | stock and restock, a full pack, coins (bank = `FAIL bank: …` / "the bank has no"; the `QUEST … bank:` plan line is not a failure) |
| reach | 1.5 | the engine's reach rule for that op (quest failures.md §2) |
| wait, login, target-gone | ≤0.5 | noise unless it's the only thing a bot does |

## Which skill a brief needs
| job | skill |
|---|---|
| Crafter, Runner, Ferry, Miner, BankFerry, Courier, Mule, HideRunner | `rc-army` |
| Quartermaster, Gatherer, Quester, Woodcutter, Digger, Fisher, Thief, Cook, Smith, Treasurer, Carrier | `fleet` |
| Duelist while questing (`quest-stuck`, a `quest …` place) | `quest` |
| Duelist with a SLAYER line (`slayer-stuck`, `slayer-unsafe`) | `docs/factions/features/slayer.md` and `slayer.rs` (no skill yet) |
| Duelist in combat, Buyer | `docs/COMBAT.md`, `duel.rs`, `supply.rs` (no skill yet) |
| any job, class path / path-unsafe / recover-help | `webwalk` too |
| any trade, desk or timing class | `tick-perfect` too |

## The loop (the orchestrating session runs it; subagents can't spawn subagents)
**Script first, model second** (user, 2026-11-30; replaces the 2026-11-26 "every cycle is a sprint" rule). Measured
11-21..27: 238 watchdog + 149 debug runs in one session while incidents stayed at ~125k per 37 h. A model only wakes
for what changed.
1. Every 30 min (`/loop 30m`), run **`bots/tools/triage-gate.py`** (plain Bash, no agent). It runs `triage.py --json`
   in every pod, compares each cluster with the last run, and prints `NEW` / `GROWING` lines and then `GATE: quiet` or
   `GATE: <n> changed`. **Quiet means reply in one line and stop.** Steady known clusters are backlog, not a wake-up.
2. Only on changed lines, spawn **`watchdog`** (haiku, read-only) with them. It runs `fixes.py check`, `triage.py --brief 5` and
   `rcarmy-health.py`, and returns at most 5 BRIEF lines, **one per root cause** (merge clusters that share one).
3. For each BRIEF, spawn **`debug`** (sonnet; at most 2 at once) with the brief verbatim. It proves a cause, then ships
   a fix for the whole cluster, or one diagnostic log line, each with a ledger entry, or writes a handoff.
4. For each handoff, spawn **`quester`** (sonnet) for quest work, or `general-purpose` with `model: "sonnet"`.
   Start the loop with one command:
   `/loop 30m Run one triage cycle (triage skill): run bots/tools/triage-gate.py; if GATE: quiet, reply in one line and stop; otherwise spawn the watchdog with the NEW/GROWING lines, then one debug agent per BRIEF (at most 2 at once, background); reply with one line per brief.`
5. Backlog items (`docs/BACKLOG.md`) are picked deliberately inside the WIP limit (CLAUDE.md "Working efficiently"),
   not to fill free agent slots every cycle.
6. Never fork. The `.claude/hooks/guard-agent.py` hook denies forks, and any untyped agent that doesn't set a model.

## Where the army runs
The army runs in two pods: `swarm-rc` (the RC group) and `swarm` (fleet, steels, supply); `scripts/swarm.sh`,
docs/BOTS.md. `triage.py`, `fixes.py` and `quest-stuck.py` run in every swarm pod (swarm, swarm-rc, swarm-wood) on its state, one
section each, with the checkout's own copy streamed in (podrun.py); `SWARM=swarm-rc …` limits them to one pod. Logs: `SWARM=<sts> scripts/swarm.sh logs 200`.

## Rules for everyone in the loop
- **Read narrowly:** triage and fixes first, then `scripts/swarm.sh logs 5000 | grep -a "<Bot>: " | tail -40 | cut -c1-250`,
  then `grep -n` and a 20–40 line window of code. Never cat the log.
- **Instrument instead of theorising:** if two reads don't prove a cause, ship one log line at the decision point
  that separates the hypotheses (the supply-trade stall was found in one cycle this way, 2026-11-19).
- **Ship** from your own worktree; in the shared checkout only check the branch and status, pull, merge, push, then
  deploy to the pod that runs the group: `scripts/swarm.sh image && SWARM=swarm-rc scripts/swarm.sh deploy` for an
  rc job, `SWARM=swarm` otherwise. Deploys keep every bot logged in; `deploy` prints the silent gap and LOGOUTs (must
  be 0). Then `SWARM=<that pod> bots/tools/fixes.py add …` and stop.
- **Make `--expect` checkable** from incidents: "no recover-help for job:Buyer", "<quest> COMPLETE".

## Pitfalls (dated)
- **Lock order: `Shared` first, never with a module static held.** The army froze 15 min on an ABBA between supply
  `BOOK` and `Shared` (2026-11-19). `bots/tools/lock-order.py` checks it, and `cargo test` runs it
  (`locks::tests`). A freeze now logs `FREEZE: … locks held throughout: [..]` (the pair) and exits after 180 s for a
  supervised restart; triage shows those lines.
- **One lock held alone is not a deadlock**: it's a holder that never lets go (a spin, a blocking call). The
  2026-11-22 crash loop (13 restarts) was `["…role::BOTS"]` alone: one tokio worker at 100% CPU in role::plan's pick loop
  (auto quests' Run id "hazeelcult" vs ORDER "auto:hazeelcult"), the other three parked on BOTS. The FREEZE line now
  names where BOTS was taken and each thread's state/CPU (`R +200` = spinning), and `freeze-sample` lines follow: run
  `bots/tools/freeze-sample.py symbolize <binary> <log>` (binary: `kubectl exec swarm-0 -c rcarmy -- cat /proc/1/exe`).
  For a freeze the samples don't explain, `freeze-sample.py live` ptrace-samples the frozen pod (ephemeral debug
  container). `["Shared", X]` together with X held alone earlier is the control poll waiting on X, not a second bug.
- `LIKE '%COMPLETE%'` in sqlite is case-insensitive and matched "completed": use `GLOB` (2026-11-19).
- Desk lines carry the partner's name, not the owner's: triage attributes them to the partner (2026-11-19).
- Run from a worktree, the tools stream that worktree's code into the pods; the state read is always the pod's.
- A refused reload once left three "shipped" fixes off the live binary: `fixes.py check` reads NOT-LIVE until a
  restart whose `army up … sha X` contains the commit (2026-11-19). The pods have no git: every entry filed just after
  its deploy fell back to its ledger time and read NOT-LIVE until the next deploy, so podrun now streams the commit graph
  in and liveness is ancestry of the running sha (2026-11-22).
- The watchdog briefed 5 incidents from before the pod's last deploy in one cycle, and read the stale host `.tui`
  once (2026-11-22): hence the reload window by default, `regressed-since-reload`, `--deaths`/`--completes`, and no
  host fallback.
- The `death` class matched "Oh dear you are dead" quoted in STUCK reports' last messages; it's anchored now (2026-11-22).
- A fix filed without `SWARM` lands in every pod's ledger; the pod without that group never confirms it (2026-11-19).
- A data-only fix (fleet-sites.json, steward.py) is no `army up` commit but is still ledgered, with the metric as the expectation, not a
  silence: clay (iteration 12) is `SWARM=swarm bots/tools/fixes.py add --scope job:Digger --sha <sha> --class death --at 2986,3239,16 --expect
  "no Digger death at clay_rimmington, and fleet.qm.ore_in clay > 0 within 2 h of the deploy" --by <agent>`; read the number with
  `scripts/swarm.sh status`, since `fixes.py check` only counts incidents. A regeneration of `bots/data/fleet-sites.json` is checked with
  `python3 bots/tools/gen-fleet-sites.py --check` (needs the webwalk build and data: its header).
