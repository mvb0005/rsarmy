#!/usr/bin/env bash
# Validate project skills: frontmatter parses, name == dir, description present, and every repo path a
# skill mentions (scripts/…, docs/…, infra/…, .claude/…, server/<repo>/<path>) exists.
# Usage: scripts/check-skills.sh            (exit 1 on any problem)
set -euo pipefail
cd "$(dirname "$0")/.."
exec python3 -I - "$PWD" <<'PY'
import os, re, sys, yaml
root = sys.argv[1]; bad = 0
path_re = re.compile(r'(?<![\w/.-])((?:scripts|docs|infra|\.claude|server/(?:engine|content|webclient))/[\w./-]*\w)')
for name in sorted(os.listdir(f"{root}/.claude/skills")):
    p = f"{root}/.claude/skills/{name}/SKILL.md"
    if not os.path.isfile(p):
        continue
    text = open(p).read()
    m = re.match(r'^---\n(.*?)\n---\n', text, re.S)
    errs = []
    if not m:
        errs.append("no frontmatter")
    else:
        try:
            fm = yaml.safe_load(m.group(1)) or {}
            if fm.get("name") != name: errs.append(f"name {fm.get('name')!r} != dir {name!r}")
            if len(str(fm.get("description", ""))) < 40: errs.append("description missing/too short")
        except yaml.YAMLError as e:
            errs.append(f"bad YAML: {e}")
    for ref in sorted(set(path_re.findall(text))):
        if '<' in ref or '*' in ref: continue
        if not os.path.exists(os.path.join(root, ref)):
            errs.append(f"missing path: {ref}")
    if f"`{name}`" not in open(f"{root}/CLAUDE.md").read():
        errs.append("not listed in the CLAUDE.md skills table")
    lines = text.count("\n")
    if lines > 200: errs.append(f"{lines} lines (keep SKILL.md lean)")
    print(("FAIL " if errs else "ok   ") + name + "".join(f"\n       - {e}" for e in errs))
    bad |= bool(errs)
sys.exit(1 if bad else 0)
PY
