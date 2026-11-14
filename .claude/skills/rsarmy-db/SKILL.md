---
name: rsarmy-db
description: Query or modify the in-cluster LostCity MariaDB (accounts, staff levels, login state, sessions, hiscores) via scripts/db.sh, and test DB migrations. Use it whenever the user wants to make an account staff/mod/admin/developer, look up or reset accounts, fix "already logged in" or stuck-login problems, inspect bot accounts in bulk, run SQL, or check a prisma migration. Don't hand-roll kubectl exec mariadb commands.
---

# The rsarmy database

MariaDB 11.4, StatefulSet `db` in ns `rsarmy`, database `lostcity`, schema = `server/engine/prisma/multiworld/schema.prisma`
(read it before writing queries; upstream changes it). Use the helper, which pulls the password from the secret:

```bash
scripts/db.sh -e "SELECT id, username, staffmodlevel, registration_date FROM account ORDER BY id DESC LIMIT 20"
scripts/db.sh < some.sql
```

## Staff levels (verified in `ClientCheatHandler.ts`, rev 274)
| level | meaning |
|---|---|
| 0 | player |
| 2 | moderator (cheat commands get logged) |
| 3 | admin (`setvar` and other economy-destructive commands; can walk into unallocated zones) |
| 4 | developer: all commands incl. `~debugproc`, **only when `production=false`** (not world-0, which is production) |

**The DB level counts on `world-0`, which runs `production=true` (since 2026-11-14).** On a `production=false` world it's
ignored: `src/server/login/LoginThread.ts:49-51` forces level 4 on every login. Bot accounts (`^bot[0-9]+$`) are
auto-registered at 3 (`RSARMY_BOT_PATTERN` / `RSARMY_BOT_STAFF_LEVEL` in `infra/k8s/base/engine.env`), so only humans and
pre-existing bots need a manual UPDATE. Accounts exist only after first login (`website.registration=false` auto-creates them):
```bash
scripts/db.sh -e "UPDATE account SET staffmodlevel=4 WHERE username='<name>'; SELECT username, staffmodlevel FROM account WHERE username='<name>'"
```
Usernames are stored lowercase (safe name). The level is read at login, so the player must log out and back in.
Recreating the cluster wipes this, so redo it after `/rsarmy-recreate`.

## Stuck "already logged in"
The login server tracks sessions in `account_login(profile, account_id, logged_in = node id, …)`. On world
startup it clears `logged_in` for that node, but only if the DB was reachable (the `wait-db` init container
exists for this reason). To fix it by hand:
```bash
scripts/db.sh -e "SELECT a.username, l.* FROM account_login l JOIN account a ON a.id=l.account_id WHERE l.logged_in<>0"
scripts/db.sh -e "UPDATE account_login SET logged_in=0, login_time=NULL WHERE logged_in=<node id>"
```
Only do this when that world is down or the account is genuinely offline. Otherwise you get duplicate sessions.

## Testing a migration before it reaches the cluster
A prisma schema change is cheaper to break in host docker than inside a fresh cluster:
```bash
docker network create rsarmy-test
docker run -d --rm --name rsarmy-dbtest --network rsarmy-test -e MARIADB_ROOT_PASSWORD=x -e MARIADB_DATABASE=lostcity mariadb:11.4
until docker exec rsarmy-dbtest healthcheck.sh --connect --innodb_initialized; do sleep 2; done
docker run --rm --network rsarmy-test -e DB_BACKEND=mysql -e DB_HOST=rsarmy-dbtest -e DB_USER=root -e DB_PASS=x -e DB_NAME=lostcity rsarmy/engine:dev migrate
docker rm -f rsarmy-dbtest; docker network rm rsarmy-test
```
(`rsarmy/engine:dev` here is the host-docker build: `docker build -f infra/docker/engine.Dockerfile -t rsarmy/engine:dev .`)

Bulk writes against bot accounts (thousands of rows) go in a single statement or a `.sql` file, not a shell loop of `db.sh` calls,
because each call is a `kubectl exec` round-trip.
