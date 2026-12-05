---
name: checkpoint
description: Close out a unit of work in rsarmy. Verify it, get it live (deploy, ledger), tick docs/ROADMAP.md, append an ADR to docs/DECISIONS.md for any decision or surprise, update docs that turned out wrong, confirm the MTG minikube profile is untouched, and commit on a feature branch. Use it after finishing any roadmap item, deploy, benchmark, or fix; when the user says "commit", "checkpoint", "wrap up", "record that", or "write it down"; or before ending a long session. Skipping it is how decisions and gotchas get lost.
---

# Checkpoint

The project keeps state in the repo, not in chat: the roadmap says what's done, DECISIONS.md says why,
and the reply shows the user what changed, with real numbers. A checkpoint keeps all three in sync with reality.

## 1. Verify first, with real numbers
Re-run whatever proves the work (`scripts/check-access.sh`, `/rsarmy-status`, tests, a benchmark). Only
measured numbers go in docs or cards. If you didn't measure it, say "not measured".

## 2. Docs
- **ROADMAP.md:** tick `- [x]` only for items whose exit condition you demonstrated. Leave partial items unchecked, with a short note under them if useful.
- **DECISIONS.md** is append-only. Never rewrite an old entry; supersede it with a new one that references it. Format:
  ```
  ## YYYY-MM-DD: <decision, stated as the choice made>
  - Why: <evidence: what was tested, numbers, alternatives rejected>
  - Reverse: <cost and how>
  ```
  Surprises (a doc was wrong, an upstream quirk, a pitfall) count as entries too. See "Phase-0 boot findings" for the style.
- **CLAUDE.md / docs/*.md:** if something you relied on was wrong (a path, a flag, an engine fact), fix it in place now, surgically. The user edits CLAUDE.md too, so don't rewrite sections wholesale.
- **Skills:** if you did a process for the second time, or a skill's steps were wrong, create or update the skill (`/make-skill`).

## 3. Live
"Done" means it runs in the cluster. A bot change: `scripts/swarm.sh image && SWARM=<swarm|swarm-rc> scripts/swarm.sh
deploy`, and the output shows the sessions resumed with `server LOGOUTs since the resume: 0`. A fix also gets a ledger
entry (`SWARM=<pod> bots/tools/fixes.py add`, triage skill). Engine, content or infra: `/rsarmy-deploy`.

## 4. MTG safety check
```bash
minikube profile list | grep -E 'minikube|rsarmy'     # minikube must be OK
kubectl config current-context                        # rsarmy (the default since 2026-11-21); minikube = MTG was started: use-context rsarmy
```

## 5. Commit
- Work in your own worktree on a feature branch (`git worktree add .claude/worktrees/<topic> -b <topic>`), never
  directly on `main`. The shared checkout `/home/mvb/rsarmy` belongs to every session: there you only check
  `git branch --show-current` (main) and `git status --short`, pull, merge and push. Never `commit -a`; `git add` the
  specific paths. Server sub-repos commit separately on their `rsarmy` branch (`/engine-change`).
- Message: imperative summary line, a body saying *why*, and the session's attribution trailer.
- Push the branch (`git push -u origin <branch>`). If the work is **verified** (tests pass and the feature was sanity-checked
  for real), merge it now from the shared checkout: `git pull --ff-only && git merge --no-edit <branch> && git push`. The user wants this without being asked. Never force-push `main`.
  If it isn't verified yet, leave it on the branch and say what's missing.

## 6. Clean up, then end the session
- Once merged, remove the worktree and the branch: `git worktree remove <path> && git branch -d <branch> &&
  git push origin --delete <branch>`. A worktree with a `target/` can be 1–6 GB. 54 GB of merged worktrees piled up
  by 2026-11-30.
- Subagent worktrees count too: remove each one after its branch is merged.
- If the session's topic has landed, write a short handoff (`docs/HANDOFF-<date>.md`, or the workspace
  `context/STATUS.md`) and tell the user to start a fresh session for the next topic (CLAUDE.md "Working efficiently").

Finish by telling the user what's verified, what's not, and anything that needs them (an MBP test, a decision).
