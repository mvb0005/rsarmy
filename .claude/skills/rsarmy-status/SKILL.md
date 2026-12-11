---
name: rsarmy-status
description: Read-only health check of the rsarmy minikube cluster AND the user's MTG `minikube` profile, covering pods, restarts, init-container and engine logs, published host ports, kubectl current-context, and pod memory. Use it whenever the user asks "is it up?", "what's running?", "why is X crashing / not ready / stuck in Init", "check the cluster", "is MTG ok?", before and after risky infra work, or as the first step of debugging any deploy or login problem. It never changes anything, so use it freely.
---

# Cluster status (read-only)

Everything here only reads. Run the parts relevant to the question. For a general "is it healthy?",
run all of them and summarise in a short table.

```bash
k() { kubectl --context rsarmy -n rsarmy "$@"; }     # function, not $K: zsh won't word-split a variable

# 1. Both profiles. MTG (`minikube`) must say OK. Never run start/stop/delete without -p rsarmy.
minikube profile list
kubectl config current-context          # `rsarmy` (the default since 2026-11-21); `minikube` means MTG was started: use-context rsarmy

# 2. Workloads
k get pods -o wide
k get events --sort-by=.lastTimestamp | tail -20

# 2b. The bot army (docs/BOTS.md): two swarm pods, each with keeper + rcarmy (+ feed in swarm)
scripts/swarm.sh status                                    # pod's running sha vs template sha, ready/restarts
k get bots -o jsonpath='{range .items[*]}{.status.phase}{"\n"}{end}' | sort | uniq -c   # Bot phases
scripts/ticks.sh 200                                       # world tick: mean must stay < 600 ms (710 at 475 players, 2026-11-19)

# 3. Host port bindings: expect 8888/43594/8899 on 127.0.0.1 AND $TS_IP; 8443/22 on 127.0.0.1 only
docker port rsarmy | sort

# 4. Reachability (from WSL; this does NOT prove the MBP can reach it, see /mbp-access-test)
source scripts/lib/host-env.sh; scripts/check-access.sh 127.0.0.1; scripts/check-access.sh $TS_IP
```

## Logs worth knowing
| Symptom | Look at |
|---|---|
| Pod stuck `Init:0/1` | `k logs <pod> -c wait-db`. It waits until the DB answers and the `account_login` table exists. |
| `db-migrate` failing | `k logs job/db-migrate` (and `--previous`) |
| World up but logins fail | `k logs deploy/login`: `ECONNREFUSED …:3306` means login started before the DB, and its `world_startup` reset may have been lost. Restart the world: `k rollout restart sts/world`. |
| Bots relog in loops / "read seed: Connection reset" | Is world-0 Ready? `k describe pod world-0` probe failures + `k get svc world-0 -o jsonpath='{.spec.publishNotReadyAddresses}'` must be `true` (rsarmy-deploy facts) |
| Army frozen (status stale, no PROF frames) | `SWARM=… scripts/swarm.sh logs 500 \| grep FREEZE` (the locks held), the triage skill |
| Config looks wrong | First line of any engine pod log: `[rsarmy] node <id> login <host:port> db <backend@host>`, and `k exec world-0 -- cat data/config/world.json` |

Memory per pod (no metrics-server installed):
```bash
for p in $(k get pods -o name | grep -v migrate); do p=${p#pod/}; c=$(k get pod $p -o jsonpath='{.spec.containers[0].name}');   # swarm pods: container rcarmy
  echo "$p $(( $(k exec $p -c $c -- cat /sys/fs/cgroup/memory.current) / 1048576 )) MiB"; done
```
Baselines (2026-11-14, idle): world-0 ≈ 764 MiB, login ≈ 292 MiB, db ≈ 105 MiB. Flag big deviations.

Engine metrics are on the management port at `:8898/prometheus` (not `/metrics`). That port is cluster-internal on
purpose, since `/setup` there can rewrite config. To read it, use `k port-forward pod/world-0 18898:8898` bound to
localhost only, then `curl -s localhost:18898/prometheus`.
