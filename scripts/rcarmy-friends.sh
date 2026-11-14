#!/usr/bin/env bash
# Sync a player's friend list with the RC army roster: add every active bot, remove retired (recycled) ones.
#   scripts/rcarmy-friends.sh [player]     (default: mvb)
# The friend server caches lists at login: the player relogs to see changes.
set -euo pipefail
cd "$(dirname "$0")/.."
PLAYER="${1:-mvb}"
read -r ACTIVE RETIRED < <(python3 - <<'PY'
import json
r = json.load(open('bots/data/rcarmy-roster.json'))
q = lambda ms: ','.join("'%s'" % m['name'].lower() for m in ms) or "''"
print(q([m for m in r if not m.get('retired')]), q([m for m in r if m.get('retired')]))
PY
)
scripts/db.sh -e "
INSERT IGNORE INTO friendlist (account_id, friend_account_id, profile)
  SELECT me.id, a.id, 'main' FROM account a JOIN account me ON me.username='$PLAYER' WHERE a.username IN ($ACTIVE);
DELETE f FROM friendlist f JOIN account me ON me.id=f.account_id AND me.username='$PLAYER'
  JOIN account a ON a.id=f.friend_account_id WHERE a.username IN ($RETIRED);
SELECT COUNT(*) AS friends FROM friendlist f JOIN account me ON me.id=f.account_id WHERE me.username='$PLAYER';"
echo "synced $PLAYER's friend list (relog to see it)"
