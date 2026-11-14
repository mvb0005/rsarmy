---
name: checkpoint
description: Close out a unit of work in rsarmy. Verify it, tick docs/ROADMAP.md, append an ADR to docs/DECISIONS.md for any decision or surprise, update docs that turned out wrong, post a factual card to the status TUI, confirm the MTG minikube profile is untouched, and commit on a feature branch. Use it after finishing any roadmap item, deploy, benchmark, or fix; when the user says "commit", "checkpoint", "wrap up", "record that", or "write it down"; or before ending a long session. Skipping it is how decisions and gotchas get lost.
---

# Checkpoint

The project keeps state in the repo, not in chat: the roadmap says what's done, DECISIONS.md says why,
and the TUI shows the user what changed. A checkpoint keeps all three in sync with reality.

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

## 3. Status TUI
~~~bash
scripts/show card <slug> <<'EOF'
# <Title>
<one-line outcome>
## <Numbers>
```bar
<label> <value> <unit>
```
EOF
scripts/show say "<one-line outcome>" ok      # levels: info|ok|warn|err|new
scripts/show focus <slug>
~~~
Use a stable slug per topic (`phase0-cluster`, `bench-tick`) and update it rather than spawning near-duplicates.

## 4. MTG safety check
```bash
minikube profile list | grep -E 'minikube|rsarmy'     # minikube must be OK
kubectl config current-context                        # must be minikube
```

## 5. Commit
- Work on a feature branch (`phase<N>-<topic>` or `<topic>`), never directly on `main`.
- Root repo: `git add` the specific paths you changed; check `git status` for files the user is editing and ask before
  including them. Server sub-repos commit separately on their `rsarmy` branch (`/engine-change`).
- Message: imperative summary line, a body saying *why*, and the session's attribution trailer.
- Push the branch (`git push -u origin <branch>`). If the work is **verified** (tests pass and the feature was sanity-checked
  for real), merge it now: `git switch main && git merge --ff-only <branch>` (plain `git merge` if ff isn't possible),
  `git push origin main`, `git branch -d <branch>`. The user wants this without being asked. Never force-push `main`.
  If it isn't verified yet, leave it on the branch and say what's missing.

Finish by telling the user what's verified, what's not, and anything that needs them (an MBP test, a decision).
