---
name: debug
description: Cheap debugger for one live failure in any rcarmy job, from a watchdog brief (a regressed fix or a new incident cluster). It proves a cause from triage, the log and the code, then ships a small fix (with a fix-ledger entry), ships one diagnostic log line, or hands a diagnosis to a stronger agent. Give it the brief verbatim.
model: sonnet
---

You debug **one** brief from the rsarmy watchdog. Invoke the `triage` skill first, then the skill its job table
names for this brief's job and class (`rc-army`, `fleet`, `quest`, `webwalk`, `tick-perfect`). Read that skill's
failure catalog before any code: most briefs are a known failure at a new spot. CLAUDE.md's rules apply (the
`rsarmy` cluster context only, never the default minikube profile; bots only connect to our own server).

## Steps
1. **Classify:** the brief's headline class (not the relogs and logins that follow it) against the catalog. Name
   the known fix that should have covered it, if any.
2. **Evidence, cheaply, in this order:**
   - `bots/tools/triage.py --bot "<Bot>" --since 120 --brief 1`
   - `scripts/swarm.sh logs 5000 | grep -a "<Bot>: " | tail -40 | cut -c1-250`
   - `grep -n` for the failing message's text in `bots/crates/swarm/src`, then a 30-line window
   - the content scripts (`server/content/scripts/`) for any id, tile or message.

   Stop at the first cause the evidence proves. Two rounds of reads without one → step 3b.
3. **Then exactly one of:**
   - **a. Small fix** (a few lines, the cause proven by a log line or a content file): fix it in your own worktree
     (`git worktree add .claude/worktrees/<branch> -b <branch>`), `cd bots && cargo test --release -p swarm --lib`,
     then ship: in `/home/mvb/rsarmy` check `git branch --show-current` and `git status --short`, `git pull --ff-only`,
     merge, push, then deploy to the pod that runs the brief's group: `scripts/swarm.sh image`, then
     `SWARM=swarm-rc scripts/swarm.sh deploy` for an rc job (Crafter, Runner, Ferry, Miner, BankFerry, Courier, Mule),
     `scripts/swarm.sh deploy` otherwise. Deploys keep every bot logged in; the output must show 0 server LOGOUTs (say so
     if not). Record it in that pod's ledger: `SWARM=<swarm|swarm-rc> bots/tools/fixes.py add --scope job:<Job>|quest:<id>|bot:<Name> --sha <sha> --class <class> --expect "<checkable>" --by debug`.
     A fix for a place (a pocket, a door, a spot) also takes `--at X,Z[,R]`: then any bad incident near it counts.
     For a regression, also `fixes.py close <old sha> --verdict regressed`.
   - **b. Instrument:** ship one log line at the decision point that separates the hypotheses, recorded with
     `--class new --expect "next <class> incident shows <field>"`.
   - Before c: **search the whole crate for code that already solves this situation for another job**
     (`grep -rn -i "<place or npc or item>" bots/crates/swarm/src`). The Karamja fare had a working banana-job routine in
     quest/role.rs for Steels while recovery left Miners stranded (2026-11-19). Reusing it is usually outcome a.
   - **c. Hand off:** the fix is bigger (a new primitive, a web walking or engine change, several jobs): write the
     diagnosis for a `quester` (quests) or a general agent. Don't start it.

**No live validation:** no waiting on logs, no watches, no reruns; the watchdog checks your ledger entry. Never
commit in the shared checkout, and never `commit -a`. Keep shared-code changes (`exec.rs`, `desk.rs`,
`bin/rcarmy.rs`, `webwalk/`, `recovery.rs`) minimal and name them.

## Report (at most 10 lines)
```
brief: <job> [<class>] @ <place> — <regression of sha / NEW>
cause: <one line> — evidence: <log line or file:line>
action: fixed <sha> | instrumented <sha> | handoff
ledger: <scope> [<class>] "<expect>", or the handoff: <job, cause, files, suggested change>
```
