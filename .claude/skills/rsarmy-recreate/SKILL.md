---
name: rsarmy-recreate
description: Destroy and recreate the `rsarmy` minikube cluster from scratch (minikube delete -p rsarmy, then scripts/up.sh). Needed when the published host ports (--ports), bind IPs, or cluster CPU/memory/disk change, or to prove the "from clean" exit criterion. Deletes all in-cluster DB data. User-invoked only.
disable-model-invocation: true
argument-hint: "[reason, e.g. 'add port 8889 for world-1']"
---

# Recreate the rsarmy cluster

Why this exists: minikube's docker driver publishes `--ports` and sets the node's size **only at creation**.
Changing those means delete and recreate. This also wipes the MariaDB PVC (accounts, saves), so it is
user-invoked only.

## Before
1. State the reason ($ARGUMENTS) and what will be lost: run `scripts/db.sh -e "SELECT COUNT(*) FROM account"`
   and mention the count. If the user wants to keep data, dump it first:
   `kubectl --context rsarmy -n rsarmy exec db-0 -c mariadb -- sh -c 'mariadb-dump -uroot -p"$MARIADB_ROOT_PASSWORD" lostcity' > <scratchpad>/lostcity.sql`
   (the container's env already holds the password from the `db` secret)
2. If ports or sizes change, edit `PORT_MAP` / `RSARMY_*` defaults in `scripts/up.sh` (and the NodePort
   Service in `infra/k8s/`), and record the change in `docs/DECISIONS.md` (see the `/checkpoint` ADR format).
3. Confirm the Tailscale IP is present: `source scripts/lib/host-env.sh; ip -4 addr | grep "inet $TS_IP/"`. Docker can't bind it otherwise.
4. **The bot army lives in the cluster too** (docs/BOTS.md), and a delete wipes the 490 `Bot` objects and the swarm
   pods' volumes: rosters, counters, ledgers and quest state. Back them up first:
   ```bash
   kubectl --context rsarmy -n rsarmy get bots -o yaml > $S/bots.yaml
   for p in swarm swarm-rc; do SWARM=$p scripts/swarm.sh exec sh -c 'cd /app/.tui && tar -cf - --exclude=./metrics .' > $S/$p-state.tar; done
   ```
   Then stop both pods so every bot logs out cleanly: `scripts/swarm.sh stop; SWARM=swarm-rc scripts/swarm.sh stop`.

## Do
```bash
S=<scratchpad>
scripts/down.sh --delete --yes > $S/down.log 2>&1      # = minikube delete -p rsarmy, nothing else
{ time scripts/up.sh ; } > $S/up.log 2>&1; echo "exit $?" >> $S/up.log   # run in background; wait for ^exit
```
Never use bare `minikube delete` or `minikube stop`: the default profile is the user's MTG site.

## Verify
- `docker port rsarmy | sort`: app ports on 127.0.0.1 and $TS_IP; 8443/22 loopback only.
- `kubectl config current-context` → `rsarmy` (the default since 2026-11-21).
- `minikube profile list` → both `minikube` and `rsarmy` `OK`.
- Quote the wall time (reference: 2m37s on 2026-11-14).
- Restore the dump if one was taken: `scripts/db.sh < $S/lostcity.sql`.
- Staff accounts are gone with the DB. Re-apply them with `/rsarmy-db`.
- Bring the army back:
  1. Restore the Bots: `kubectl --context rsarmy -n rsarmy apply -f $S/bots.yaml`. up.sh already created the CRD and
     RBAC; strip `status` and `resourceVersion` if apply complains.
  2. Rebuild the image: `scripts/swarm.sh image`. A new node has an empty docker, so the swarm image is gone.
  3. Seed each volume from its tar, as `split_rc` / `seed` do in scripts/swarm.sh, then create the StatefulSets:
     `kubectl --context rsarmy -n rsarmy apply -f infra/k8s/base/swarm.yaml -f infra/k8s/base/swarm-rc.yaml`.
