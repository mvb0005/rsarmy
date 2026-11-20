---
name: triage
description: Find, rank and debug what's going wrong across every rcarmy job (RC army, fleet, Steels, quests, couriers, Buyer, desks) with one automated loop. triage.py groups every incident by job × class × place and writes debug briefs, fixes.py records each shipped fix and checks it live, and the watchdog / debug / quester agents run the loop on cheap models. Use it whenever the user asks "what's broken", "what's stuck", "why is <bot> idle / looping / relogging / dying", "check on the bots", "did the fix work", "triage", "debug <job>", or before spawning any debugging agent.
---

# Triage: one loop for every job

**Ship, then verify.** Agents that change code don't validate live: they ship once unit tests pass and record the
expected effect in the fix ledger. A cheap watchdog compares live incidents with the ledger, and cheap debuggers take
each miss (user, 2026-11-19). Everything reads what rcarmy already records: the metrics events and snapshots
(`scripts/q`), `.tui/quest-stuck.jsonl`, `.tui/rcarmy.json` and `.tui/rcarmy-control.json`.

## Tools
```
bots/tools/triage.py                      # last 60 min: incidents → clusters, ranked by severity × distinct bots
bots/tools/triage.py --brief 3            # + debug briefs: newest example and that bot's last 8 events
bots/tools/triage.py --job Fisher --since 30 | --bot Flint | --class relog-loop | --json
bots/tools/triage.py --since 1015 --until 780   # replay a past window
bots/tools/fixes.py add --scope job:Buyer|quest:<id>|bot:<Name> --sha <sha> --class <class> --expect "<checkable>" --by <agent>
bots/tools/fixes.py add … --at X,Z[,R]    # a fix for a place: any bad incident near it is a regression
bots/tools/fixes.py check                 # REGRESSED (+ brief) / CONFIRMED / PENDING / STALE per open fix
bots/tools/fixes.py close <sha> --verdict confirmed|regressed|superseded
bots/tools/quest-stuck.py --quest <id>    # the quester's STUCK reports, with stage and step (quest skill)
scripts/rcarmy-health.py                  # one line: OK or ALERT (army down, stale status, crafter idle, …)
```
Suppressed by design: paused bots, the 3 minutes after a hot reload (relogs and logins), and everything when the
status file is stale (triage prints `ARMY DOWN` and nothing else).
One root usually shows as several classes on the same bots (no path → too many failures → relog → login failed).
triage clusters them; **debug the headline class, not the tail.**

## Classes: severity, and the first check (defined in triage.py `CLASSES`)
| class | sev | first check |
|---|---|---|
| supply-lost | 5 | the Buyer's tripwire line: exec, main_if, last msgs (supply.rs) |
| death | 5 | `scripts/q deaths 60`; site and nearest npc; danger caps (webwalk skill) and food (quest/survive.rs) |
| recover-help | 5 | position and level: a floor or pocket recovery.rs doesn't know (`docs/RECOVERY.md`) |
| relog-loop | 4 | the "last:" failure inside it is the real class; a relog fixes nothing that's positional |
| wedged | 4 | the exec step that never ends (exec.rs deadline) |
| quest-stuck, livelock | 3 | quest skill: `quest-stuck.py` and `.claude/skills/quest/failures.md` |
| trade-watchdog | 3 | which side stopped running its desk code (tick-perfect skill; log both sides of the window) |
| ui-stuck, dialogue | 2 | the interface id and the step that opened it |
| desk-fail | 2 | the desk's RATE lines and the partner's position (desk.rs) |
| path, path-unsafe | 2 | `bots/target/release/webwalk route A B` with the bot's caps (webwalk skill); a missing transport, fare or cap |
| bank, shop | 1–2 | stock and restock, a full pack, coins |
| reach | 1.5 | the engine's reach rule for that op (quest failures.md §2) |
| wait, login, target-gone | ≤0.5 | noise unless it's the only thing a bot does |

## Which skill a brief needs
| job | skill |
|---|---|
| Crafter, Runner, Ferry, Miner, BankFerry, Courier, Mule, HideRunner | `rc-army` |
| Quartermaster, Gatherer, Quester, Woodcutter, Digger, Fisher, Thief, Cook, Smith, Treasurer, Carrier | `fleet` |
| Duelist while questing (`quest-stuck`, a `quest …` place) | `quest` |
| Duelist in combat, Buyer | `docs/COMBAT.md`, `duel.rs`, `supply.rs` (no skill yet) |
| any job, class path / path-unsafe / recover-help | `webwalk` too |
| any trade, desk or timing class | `tick-perfect` too |

## The loop (the orchestrating session runs it; subagents can't spawn subagents)
1. Every 30 min (`/loop 30m`), spawn **`watchdog`** (haiku, read-only). It runs `fixes.py check`,
   `triage.py --brief 5` and `rcarmy-health.py`, and returns at most 5 BRIEF lines.
2. For each BRIEF, spawn **`debug`** (sonnet; at most 3 at once) with the brief verbatim. It proves a cause, then
   ships a small fix or one diagnostic log line, each with a ledger entry, or writes a handoff.
3. For each handoff spawn **`quester`** (opus) for quest work, or a general-purpose agent with the handoff for
   anything else.
   Start it with one command in the orchestrating session:
   `/loop 30m Run one triage cycle (triage skill): spawn the watchdog agent; for each BRIEF spawn a debug agent (at most 3 at once, background) with the brief verbatim; give handoffs to a quester (quests) or a general agent; when they are done, if main has commits the running army doesn't (scripts/swarm.sh status shows the image sha), run scripts/swarm.sh deploy once (the release train: every bot relogs, ~8 min); reply with one line per brief.`
4. Never fork for this: a fork starts with the parent's whole context (50 forks re-read 2.1 G tokens, 2026-11-18/19).

## Where the army runs
The army is the `swarm-0` pod (StatefulSet `swarm`, `scripts/swarm.sh`; docs/BOTS.md). `triage.py`, `fixes.py` and
`quest-stuck.py` re-run themselves inside it when it runs, on its state. The log is `scripts/swarm.sh logs 200`, not
`.tui/rcarmy.log`. Releases are images tagged with the git sha: `scripts/swarm.sh deploy` (the release train).

## Rules for everyone in the loop
- **Read narrowly:** triage and fixes first, then `scripts/swarm.sh logs 5000 | grep -a "<Bot>: " | tail -40 | cut -c1-250`,
  then `grep -n` and a 20–40 line window of code. Never cat the log.
- **Instrument instead of theorising:** if two reads don't prove a cause, ship one log line at the decision point
  that separates the hypotheses (the supply-trade stall was found in one cycle this way, 2026-11-19).
- **Ship** from your own worktree; in the shared checkout only check the branch and status, pull, merge, push and
  `scripts/rcarmy.sh reload`. Then `fixes.py add` and stop.
- **Make `--expect` checkable** from incidents: "no recover-help for job:Buyer", "<quest> COMPLETE".

## Pitfalls (dated)
- **Lock order: `Shared` first, never with a module static held.** The army froze 15 min on an ABBA between supply
  `BOOK` and `Shared` (2026-11-19). `bots/tools/lock-order.py` checks it, and `cargo test` runs it
  (`locks::tests`). A freeze now logs `FREEZE: … locks held throughout: [..]` (the pair) and exits after 180 s for a
  supervised restart; triage shows those lines.
- `LIKE '%COMPLETE%'` in sqlite is case-insensitive and matched "completed": use `GLOB` (2026-11-19).
- Desk lines carry the partner's name, not the owner's: triage attributes them to the partner (2026-11-19).
- Run the tools from a worktree and they still read the main checkout's `.tui` (resolved via git).
- A refused hot reload left three "shipped" fixes off the live binary; `rcarmy.sh reload` now exits 2 on REFUSED and
  3 when unconfirmed, and `fixes.py check` reads NOT-LIVE until a reload resumes after the fix (2026-11-19).
- `rcarmy.sh reload` used to print the newest *old* "hot reload" line, so a refusal looked like this reload's result,
  and a later request could look ignored (2026-11-19).
