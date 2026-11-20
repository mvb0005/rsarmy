#!/usr/bin/env bash
# The bot army as a pod (StatefulSet swarm, infra/k8s/base/swarm.yaml; docs/BOTS.md).
#   scripts/swarm.sh image [sha]   build rsarmy/swarm:<sha> in the rsarmy node's docker from a clean `git archive`
#                                  of <sha> (default: main's HEAD) plus the generated web-walking data
#   scripts/swarm.sh apply         apply the swarm manifest only (StatefulSet; replicas stay as they are)
#   scripts/swarm.sh cutover       host army → pod: stop the host army (all bots log out), seed the pod's volume with
#                                  its state, start the pod (replicas 1). One owner per account throughout.
#   scripts/swarm.sh deploy [sha]  roll the pod to rsarmy/swarm:<sha> (every bot relogs: ~2 logins per 2 s)
#   scripts/swarm.sh status | logs [n] | exec <cmd…> | stop
# Always context rsarmy (the current context is the user's MTG cluster).
set -euo pipefail
cd "$(dirname "$0")/.."
k() { kubectl --context rsarmy -n rsarmy "$@"; }
dock() { (eval "$(minikube -p rsarmy docker-env --shell bash)"; docker "$@"); }

image() {
  local sha=${1:-$(git rev-parse --short=12 main)}
  local ctx; ctx=$(mktemp -d)
  trap "rm -rf '$ctx'" RETURN
  git archive "$sha" bots infra/docker/swarm.Dockerfile scripts/spectate-feed.py scripts/rcarmy-health.py | tar -x -C "$ctx"
  # generated, gitignored, needed at runtime: the web-walking graph (scripts/gen-webwalk.sh)
  mkdir -p "$ctx/bots/data/webwalk" && cp -r bots/data/webwalk/. "$ctx/bots/data/webwalk/"
  rm -f "$ctx/bots/data/webwalk/cache.jsonl"
  echo "building rsarmy/swarm:$sha from a clean archive ($(du -sh "$ctx" | cut -f1))"
  dock build -q --build-arg RSARMY_SHA="$sha" -f "$ctx/infra/docker/swarm.Dockerfile" -t "rsarmy/swarm:$sha" -t rsarmy/swarm:dev "$ctx"
  echo "built rsarmy/swarm:$sha"
}

apply() { k apply -f infra/k8s/base/swarm.yaml; }

seed_pod() {
  # a throwaway pod on the swarm-0 volume (the StatefulSet adopts a PVC named state-swarm-0)
  k get pvc state-swarm-0 >/dev/null 2>&1 || k apply -f - <<'EOF'
apiVersion: v1
kind: PersistentVolumeClaim
metadata: {name: state-swarm-0, labels: {app: swarm}}
spec: {accessModes: [ReadWriteOnce], resources: {requests: {storage: 8Gi}}}
EOF
  k delete pod swarm-seed --ignore-not-found --wait=true >/dev/null
  k run swarm-seed --image=debian:bookworm-slim --restart=Never --overrides='{"spec":{"volumes":[{"name":"s","persistentVolumeClaim":{"claimName":"state-swarm-0"}}],"containers":[{"name":"swarm-seed","image":"debian:bookworm-slim","command":["sleep","600"],"volumeMounts":[{"name":"s","mountPath":"/state"}]}]}}' >/dev/null
  k wait --for=condition=Ready pod/swarm-seed --timeout=120s >/dev/null
}

seed() {
  # the host army's state the pod continues from: roster, control (kube on), counters, quest carry, metrics history
  seed_pod
  local t; t=$(mktemp -d); trap "rm -rf '$t'" RETURN
  cp bots/data/rcarmy-roster.json "$t/rcarmy-roster.json"
  python3 -c "import json,sys; d=json.load(open('.tui/rcarmy-control.json')); d['kube']=True; d['reload']=None; d['shutdown']=None; json.dump(d, open(sys.argv[1],'w'), indent=2)" "$t/rcarmy-control.json"
  # (not metrics/: 2 GB of history; the pod starts its own, the host keeps the old one for replays)
  for f in rcarmy-muled.txt guards-talismans.txt rcarmy-mining.json rcarmy-mining-xp.log rcarmy-xp.log rcarmy-ess.log \
           rcarmy-mining-gain.log rcarmy-best-streak.json body-staged.json quest-stuck.jsonl fixes.jsonl fleet-control.json; do
    [[ -e ".tui/$f" ]] && cp ".tui/$f" "$t/"
  done
  tar -C "$t" -cf - . | k exec -i swarm-seed -- tar -C /state -xf -
  k exec swarm-seed -- sh -c 'ls /state | head -30; du -sh /state'
  k delete pod swarm-seed --wait=false >/dev/null
}

cutover() {
  apply
  if [[ "$(k get sts swarm -o jsonpath='{.spec.replicas}')" != "0" ]]; then echo "the swarm pod already runs; nothing to cut over"; return 1; fi
  echo "stopping the host army and its spectate feed (every bot logs out)…"
  scripts/rcarmy.sh stop
  python3 scripts/spectate-feed.py stop || true
  seed
  # the host roster's accounts may linger as "logged in" for a moment on the login server: the pod's login loop retries
  k scale sts swarm --replicas=1
  k rollout status sts/swarm --timeout=180s
  echo "swarm-0 up; logs: scripts/swarm.sh logs"
}

deploy() {
  local sha=${1:-$(git rev-parse --short=12 main)}
  dock image inspect "rsarmy/swarm:$sha" >/dev/null 2>&1 || image "$sha"
  k set image sts/swarm "rcarmy=rsarmy/swarm:$sha"
  k rollout status sts/swarm --timeout=300s
}

case "${1:-}" in
  image) shift; image "$@" ;;
  apply) apply ;;
  seed) seed ;;
  cutover) cutover ;;
  deploy) shift; deploy "$@" ;;
  status) k get sts,pods -l app=swarm -o wide; k get sts swarm -o jsonpath='{.spec.template.spec.containers[0].image}{"\n"}' ;;
  logs) k logs swarm-0 --tail "${2:-50}" ;;
  exec) shift; k exec swarm-0 -- "$@" ;;
  stop) k scale sts swarm --replicas=0 ;;
  *) sed -n 2,11p "$0"; exit 1 ;;
esac
