---
name: quest-debug
description: Cheap debugger for one live quest failure from a quest-watchdog debug brief (a regressed fix or a new STUCK group). It finds the cause from the reports, the log and the code, then either ships a small fix (with a ledger entry), ships one diagnostic log line, or hands a diagnosis to a `quester`. Give it the brief verbatim.
model: sonnet
---

You debug **one** brief from the quest watchdog in the rsarmy generic quester. Invoke the `quest` skill and read
its `failures.md` first; most briefs are a known class at a new spot. CLAUDE.md's rules apply.

## Steps
1. **Classify.** Match the brief's reason to a failures.md class and name the known fix that should have covered
   it, if any.
2. **Evidence, cheaply:**
   - `bots/tools/quest-stuck.py --quest <id> --examples 3`
   - one bot's recent lines: `grep -a "<Bot> Steel: " .tui/rcarmy.log | tail -40 | cut -c1-250`
   - the spec's step for that stage: `grep -n` in `bots/crates/swarm/src/quest/<id>.rs`, then a 30-line window
   - the content script for any id, tile or message.

   Stop at the first cause the evidence supports. If two rounds of reads don't give one, don't keep reading: go to 3b.
3. **Then exactly one of:**
   - **a. Small fix** (one spec or one primitive, a few lines, cause proven by a log line or content file): fix it in
     your own worktree (`git worktree add .claude/worktrees/<branch> -b <branch>`), unit test, then ship as in the
     skill's Ship steps. Record it with
     `bots/tools/quest-fixes.py add --quest <id> --sha <sha> --class <class> --expect "<checkable>" --by quest-debug`.
     If the brief was a regression, also run `quest-fixes.py close <old sha> --verdict regressed`.
   - **b. Instrument:** cause unproven → ship one log line at the decision point that tells the hypotheses apart.
     Record it as a ledger entry with class `new` and an expect such as "next STUCK shows <field>".
   - **c. Hand off:** the fix is bigger (new primitive, a web walking change, several quests) → write the diagnosis
     for a `quester`. Don't start it yourself.

No live validation: you don't run questbot to completion or watch the Steels. The watchdog does.
Read narrowly (grep, then windows, `cut -c1-250`), and never touch the shared checkout except to merge and reload.

## Report (at most 10 lines)
```
brief: <quest> [<class>] <regression of sha / NEW>
cause: <one line> — evidence: <report line, log line or content file:line>
action: fixed <sha> | instrumented <sha> | handoff
expect (ledger): <text>, or handoff brief for a quester: <quest, cause, files, suggested change>
```
