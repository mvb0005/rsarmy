#!/usr/bin/env bash
# SQL against the in-cluster MariaDB (ns rsarmy, pod db-0, database lostcity). Always --context rsarmy.
#   scripts/db.sh                                   interactive mariadb shell (needs a TTY)
#   scripts/db.sh -e "SELECT username, staffmodlevel FROM account"
#   scripts/db.sh < file.sql
# Password comes from the in-cluster `db` secret, so nothing is hardcoded here.
set -euo pipefail
k() { kubectl --context rsarmy -n rsarmy "$@"; }
secret=$(k get secret -l app.kubernetes.io/part-of=rsarmy -o name | grep '^secret/db-' | head -1)
[[ -n "$secret" ]] || { echo "db secret not found; is the stack up? (scripts/up.sh)" >&2; exit 1; }
pass=$(k get "$secret" -o jsonpath='{.data.MARIADB_ROOT_PASSWORD}' | base64 -d)
tty=(-i); [[ -t 0 && $# -eq 0 ]] && tty=(-it)
exec kubectl --context rsarmy -n rsarmy exec "${tty[@]}" db-0 -c mariadb -- \
    mariadb -uroot -p"$pass" --table lostcity "$@"
