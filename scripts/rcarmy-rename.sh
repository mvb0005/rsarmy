#!/usr/bin/env bash
# Rename a LOGGED-OUT bot account: account.username + its save file on the login server.
# Everything else in the DB is keyed by account id. Called by rcarmy (one bot at a time); safe to run by hand.
#   scripts/rcarmy-rename.sh "Geode001" "Ada Flint"
set -euo pipefail
cd "$(dirname "$0")/.."
safe() { printf '%s' "$1" | tr 'A-Z ' 'a-z_'; }
old=$(safe "$1"); new=$(safe "$2")
[[ "$new" =~ ^[a-z0-9_]{1,12}$ ]] || { echo "bad new name: $new" >&2; exit 2; }
db() { scripts/db.sh --skip-table -N -B -e "$1"; }
id=$(db "SELECT id FROM account WHERE username='$old'")
[[ -n "$id" ]] || { echo "no account $old" >&2; exit 3; }
[[ -z "$(db "SELECT id FROM account WHERE username='$new'")" ]] || { echo "account $new already exists" >&2; exit 4; }
# the world hands the save to the login server on logout: wait until the login server shows it logged out
for _ in $(seq 1 30); do
  [[ "$(db "SELECT COALESCE(MAX(logged_in),0) FROM account_login WHERE account_id=$id")" == "0" ]] && break
  sleep 1
done
[[ "$(db "SELECT COALESCE(MAX(logged_in),0) FROM account_login WHERE account_id=$id")" == "0" ]] || { echo "$old still logged in" >&2; exit 5; }
kubectl --context rsarmy -n rsarmy exec deploy/login -c login -- sh -c \
  "cd data/players/main && test -f '$old.sav' && test ! -e '$new.sav' && mv '$old.sav' '$new.sav'" \
  || { echo "save file move failed ($old.sav → $new.sav)" >&2; exit 6; }
db "UPDATE account SET username='$new' WHERE id=$id" \
  || { kubectl --context rsarmy -n rsarmy exec deploy/login -c login -- sh -c "cd data/players/main && mv '$new.sav' '$old.sav'"; echo "db update failed; save moved back" >&2; exit 7; }
echo "renamed $old → $new (account $id)"
