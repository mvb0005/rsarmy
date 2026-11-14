---
name: make-skill
description: Create or update a project skill in .claude/skills/ for rsarmy, following the repo's conventions. Use it whenever a process has now been done twice in this repo (a deploy variant, a debugging routine, a benchmark run, an upstream sync, adding a world), when a skill's steps turned out wrong or incomplete, or when the user says "make this a skill", "remember how to do this", or "codify this". The house rule is that a process done more than once gets a skill.
---

# Make or update an rsarmy skill

## When
- **Second time rule:** the second time you do a multi-step process, capture it. The first run teaches
  you the real steps and pitfalls. Writing a skill before then is guessing, so a not-yet-run process
  belongs in docs/DEVELOPMENT.md as a standard instead.
- **Correction rule:** if you follow a skill and it's wrong (a path moved, a flag changed, a step missing),
  fix the skill in the same session. A stale skill is worse than none.
- Check `ls .claude/skills/` first. Extend an existing skill rather than adding an overlapping one, because
  overlapping descriptions make triggering ambiguous.

## Shape
```
.claude/skills/<kebab-name>/SKILL.md       # < ~150 lines; frontmatter + body
.claude/skills/<kebab-name>/<helper>.sh    # only if the skill is the sole user; else put it in scripts/
```
Frontmatter:
```yaml
---
name: <kebab-name>                 # = directory name
description: <what it does + when to use it, with the user's likely phrasings; a little pushy, since skills undertrigger>
disable-model-invocation: true     # ONLY for destructive or expensive ones (e.g. rsarmy-recreate); user runs /name
argument-hint: "[...]"             # optional, with $ARGUMENTS in the body
---
```

## Body conventions
- **Thin wrapper over the repo.** Point at `scripts/*.sh` and `docs/*.md`, and don't duplicate them. If a
  skill needs a deterministic multi-command step, put it in a script under `scripts/` and call that.
- **Explain why** a step exists (one clause is enough). The model then handles variations, where bare rules would break.
- **Pitfalls you actually hit**, with the date, e.g. "`pkill -f` killed its own shell (2026-11-14)". These are the most valuable lines.
- **Safety baked in:** every snippet uses `kubectl --context rsarmy` and `minikube -p rsarmy`. Use zsh-safe
  shell (functions, not `$CMD` strings). Outward-facing or destructive actions say "ask the user first".
- **Verification step** with the concrete success signal (exact log line, exit code, expected output).
- Numbers in a skill are baselines with dates ("≈764 MiB idle, 2026-11-14"), not promises.

## After writing
1. Validate: `scripts/check-skills.sh` (frontmatter parses, the name matches the directory, referenced repo paths exist).
2. Add the skill to the index table in CLAUDE.md ("Skills").
3. Commit with the work that motivated it (`/checkpoint`).
