# Overseer agent (always-on)

An always-on agent that manages the bot army, built on the five primitives from
[Building always-on agents](https://claude.com/resources/articles/building-always-on-agents). It sleeps, wakes for a
**run** (a headless `claude -p` session), does the work, saves memory, and sleeps again.

| primitive | here |
|---|---|
| inbox | `events` table in `.tui/overseer.db` (deduped). Written by the log watcher (HELP, PANIC, supply watchdog, relog loops, crafter deaths, unreachable guards), the status watcher (stale status, Runelord xp/h < 50k, bots offline), timers, and `scripts/overseer.sh send` |
| timers | `timers` table: health check every 30 min + follow-ups the agent sets (`overseer.sh followup`) |
| worker | one at a time; batches pending events into one run; failed runs retry once, slowly. **Quota throttle:** at most one run per 30 min (`MIN_GAP_S`); only `URGENT` kinds (Runelord died, RECOVER HELP, crafter teleported, user message, approval answer) start a run sooner. Routine alarms wait and ride along |
| memory | `.tui/overseer/memory/`: `instructions.md`, `index.md`, `reported.md` every run; `notes/`, `progress/` on demand (seeded from `memory-seed/`) |
| permissions | `--permission-mode dontAsk` + allow-list in `overseerd.py`: read anything, hot reload, `ctl.py` (pause/resume/relog a bot, runners, duel_mode), read-only kubectl on `rsarmy`, memory edits, TUI posts. Everything else (code, builds, git, outward-facing) → `overseer.sh ask` → you approve/deny → the answer resumes the same session |
| outbox | the agent posts to the TUI (`scripts/show say/card`); approval requests appear as the `overseer-approvals` card |

```bash
scripts/overseer.sh start | stop | status
scripts/overseer.sh send "check why miners are slow"
scripts/overseer.sh approvals ; scripts/overseer.sh approve 3 ; scripts/overseer.sh deny 3 "not now"
scripts/overseer.sh runs ; scripts/overseer.sh events ; scripts/overseer.sh tail
```

Cost: ~$0.35-0.80 per run on the first runs (2026-11-15). Runs only on events and the 30-min heartbeat.
Not yet: auto-start after a host reboot (run `scripts/overseer.sh start`), an approve key in the TUI.
Pitfall (2026-11-15): the allow-list matches whole commands, so a compound `cd …; ls …` is denied; the system prompt
tells the agent to use one plain command per call and the Read tool for files.
