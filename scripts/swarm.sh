#!/usr/bin/env bash
# The bot army as a pod (StatefulSet swarm, infra/k8s/base/swarm.yaml; docs/BOTS.md).
#   scripts/swarm.sh image [sha]   build rsarmy/swarm:<sha> in the rsarmy node's docker from a clean `git archive`
#                                  of <sha> (default: main's HEAD) plus the generated web-walking data
#   scripts/swarm.sh apply         apply the swarm manifest only (StatefulSet; replicas stay as they are)
#   scripts/swarm.sh cutover       host army → pod: stop the host army (all bots log out), seed the pod's volume with
#                                  its state, start the pod (replicas 1). One owner per account throughout.
#   scripts/swarm.sh deploy [sha]  rsarmy/swarm:<sha> into $SWARM's running pod WITHOUT logouts (only its rcarmy and
#                                  feed containers restart; the keeper holds the sockets). Every other swarm StatefulSet
#                                  only gets it in its template: it takes it when its pod is next recreated.
#   scripts/swarm.sh recreate      apply a template change (keeper, volumes, args) by deleting the pod: every bot relogs
#   scripts/swarm.sh webwalk-apply | webwalk-seed | webwalk-deploy [sha] | webwalk-info   the web-walking service pod
#   scripts/swarm.sh split-rc       the RC group into its own pod swarm-rc (rc bots relog there, crafter last)
#   scripts/swarm.sh split wood     the Woodcutters and the Cutler into group wood, pod swarm-wood (they relog there once)
#   scripts/swarm.sh ctl ['{"runners": 80}']   print the pod's control file, or merge JSON into it (polled every 2 s;
#                                  nested objects merge key by key: '{"fleet": {"smiths": 12}}' keeps the rest of fleet)
#   scripts/swarm.sh state [file]   print a file of the pod's state (default rcarmy.json; quest-stuck.jsonl, fixes.jsonl…)
#   scripts/swarm.sh status | logs [n] | exec <cmd…> | stop
#   SWARM=swarm-rc scripts/swarm.sh …   act on the RC pod instead of swarm
# Always context rsarmy (the current context is the user's MTG cluster).
set -euo pipefail
cd "$(dirname "$0")/.."
k() { kubectl --context rsarmy -n rsarmy "$@"; }
# which StatefulSet: SWARM=swarm (fleet, steels, supply), SWARM=swarm-rc (the RC group) or SWARM=swarm-wood (woodcutters)
STS=${SWARM:-swarm}; POD=$STS-0; MANIFEST=infra/k8s/base/$STS.yaml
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

apply() { k apply -f "$MANIFEST"; }

seed_pod() {
  # a throwaway pod on the swarm-0 volume (the StatefulSet adopts a PVC named state-swarm-0)
  k get pvc "state-$POD" >/dev/null 2>&1 || k apply -f - <<EOF
apiVersion: v1
kind: PersistentVolumeClaim
metadata: {name: state-$POD, labels: {app: $STS}}
spec: {accessModes: [ReadWriteOnce], resources: {requests: {storage: 8Gi}}}
EOF
  k delete pod swarm-seed --ignore-not-found --wait=true >/dev/null
  k run swarm-seed --image=debian:bookworm-slim --restart=Never --overrides='{"spec":{"volumes":[{"name":"s","persistentVolumeClaim":{"claimName":"'"state-$POD"'"}}],"containers":[{"name":"swarm-seed","image":"debian:bookworm-slim","command":["sleep","600"],"volumeMounts":[{"name":"s","mountPath":"/state"}]}]}}' >/dev/null
  k wait --for=condition=Ready pod/swarm-seed --timeout=120s >/dev/null
}

seed() {
  # the host army's state the pod continues from: roster, control (kube on), counters, quest carry, metrics history
  seed_pod
  local t; t=$(mktemp -d); trap "rm -rf '$t'" RETURN
  cp bots/data/rcarmy-roster.json "$t/rcarmy-roster.json"
  python3 -c "import json,sys; d=json.load(open('.tui/rcarmy-control.json')); d['kube']=True; d['reload']=None; d['shutdown']=None; json.dump(d, open(sys.argv[1],'w'), indent=2)" "$t/rcarmy-control.json"
  # (not metrics/: 2 GB of history; the pod starts its own, the host keeps the old one for replays)
  for f in rcarmy-muled.txt rcarmy-mining.json rcarmy-mining-xp.log rcarmy-xp.log rcarmy-ess.log \
           rcarmy-mining-gain.log rcarmy-best-streak.json body-staged.json quest-stuck.jsonl fixes.jsonl fleet-control.json; do
    [[ -e ".tui/$f" ]] && cp ".tui/$f" "$t/"
  done
  tar -C "$t" -cf - . | k exec -i swarm-seed -- tar -C /state -xf -
  k exec swarm-seed -- sh -c 'ls /state | head -30; du -sh /state'
  k delete pod swarm-seed --wait=false >/dev/null
}

cutover() {
  apply
  if [[ "$(k get sts $STS -o jsonpath='{.spec.replicas}')" != "0" ]]; then echo "the swarm pod already runs; nothing to cut over"; return 1; fi
  echo "stopping the host army and its spectate feed (every bot logs out)…"
  scripts/rcarmy.sh stop
  python3 scripts/spectate-feed.py stop || true
  seed
  # the host roster's accounts may linger as "logged in" for a moment on the login server: the pod's login loop retries
  k scale sts $STS --replicas=1
  k rollout status sts/$STS --timeout=180s
  echo "$POD up; logs: scripts/swarm.sh logs"
}

deploy() {
  # one deploy at a time on this host (2026-11-22: during a freeze/crash loop, three agents deployed to swarm-0 within
  # minutes and every deploy logged the pod's 259 bots in fresh). Waits up to 10 min for the other deploy to finish.
  local lockf="${XDG_RUNTIME_DIR:-/tmp}/rsarmy-swarm-deploy.lock"
  exec 9>"$lockf"
  if ! flock -n 9; then
    echo "another swarm deploy is running (lock $lockf held by: $(cat "$lockf.who" 2>/dev/null)); waiting up to 10 min…"
    flock -w 600 9 || { echo "gave up waiting for the deploy lock" >&2; return 1; }
  fi
  echo "$$ $(date -u +%T) ${STS:-?} ${1:-main}" > "$lockf.who"
  # without logouts: patch the running pod's rcarmy image; the kubelet restarts only that container, the old rcarmy
  # hands its sockets to the keeper on SIGTERM, the new one takes them back and resumes (keeper.rs). The server logs a
  # player out after 100 ticks (~60-70 s) with no bytes from it, so the whole gap must stay well under that: rcarmy
  # alone first (the feed sidecar held a restart 60 s once, logging all 486 out, 2026-11-19), the feed afterwards.
  local sha=${1:-$(git rev-parse --short=12 main)} t0; t0=$(date +%s)
  dock image inspect "rsarmy/swarm:$sha" >/dev/null 2>&1 || image "$sha"
  local img="rsarmy/swarm:$sha" t1; t1=$(date +%s)
  # the web-walking service must render on the same graph the bots carry: a deploy whose image has a different graph
  # (gen-webwalk.sh ran since) rolls the service too. 2026-11-22: the swarm pods shipped a regenerated doors.json while
  # webwalk-0 kept the old one, and quest bots failed "webwalk: no render after 120 s" ~50 times in 10 min. meta.json
  # carries the gen version (in the graph id), so a transports-only regen (gen 10, 2026-11-22) rolls it too. The danger
  # layer (danger.json, danger-npcs.json: reach, walls) and the renderer's RENDER_VERSION (the graph id's r<N>) are part
  # of what a render means: 2026-11-22 r12 (walls from danger-npcs.json) deployed with the service still on r11.
  local gimg gsvc rimg rsvc
  gimg=$(dock run --rm --entrypoint md5sum "$img" /app/bots/data/webwalk/{doors,transports,meta,locs}.json /app/bots/data/webwalk/collision.bin /app/bots/data/danger.json /app/bots/data/danger-npcs.json 2>/dev/null | awk '{print $1}' | tr -d '\n')
  gsvc=$(k exec webwalk-0 -- md5sum /app/bots/data/webwalk/{doors,transports,meta,locs}.json /app/bots/data/webwalk/collision.bin /app/bots/data/danger.json /app/bots/data/danger-npcs.json 2>/dev/null | awk '{print $1}' | tr -d '\n')
  rimg=$(git show "$sha:bots/crates/swarm/src/webwalk/render.rs" 2>/dev/null | sed -n 's/^pub const RENDER_VERSION: u32 = \([0-9]*\);.*/\1/p')
  rsvc=$("$0" webwalk-info 2>/dev/null | sed -n 's/.*"graph":"[^"]*\/r\([0-9]*\)".*/\1/p')
  if [[ -n "$gimg" && "$gimg" != "$gsvc" ]] || [[ -n "$rimg" && "$rimg" != "$rsvc" ]]; then
    echo "web-walking graph or renderer (r$rimg, service r$rsvc) differs from the service's: rolling webwalk to $sha first"
    k set image sts/webwalk "webwalkd=$img" >/dev/null && k rollout status sts/webwalk --timeout=120s | tail -1
  fi
  # every swarm StatefulSet's template gets the new image (OnDelete: no restart). Only $STS's running pod is forced
  # onto it now; the others take it the next time their pod is recreated (a container crash restarts the pod's own
  # current image, not the template's: `status` shows the drift)
  local s f feed
  for s in $(k get sts -o name | sed 's#statefulset.apps/##' | grep '^swarm'); do
    f=$(k get sts "$s" -o jsonpath='{.spec.template.spec.containers[?(@.name=="feed")].name}')
    k set image "sts/$s" "rcarmy=$img" ${f:+"feed=$img"} >/dev/null
    [[ "$s" == "$STS" ]] && feed=$f
    [[ "$s" != "$STS" ]] && echo "$s: template → $sha (its pod keeps $(k get pod "$s-0" -o jsonpath='{.status.containerStatuses[?(@.name=="rcarmy")].image}' 2>/dev/null | sed 's#.*:##') until it's recreated)"
  done
  local before; before=$(k get pod $POD -o jsonpath='{.status.containerStatuses[?(@.name=="rcarmy")].restartCount}')
  # match the running container by image ID, not by name: `image` tags every build :<sha> and :dev, and the runtime
  # reports either tag in containerStatuses.image. When it said :dev, the name check never matched and the loop ran out
  # its 90 polls: 241-267 s "rollouts" for deploys that were live in ~10 s (2026-11-20/21)
  local want_id; want_id=$(dock image inspect -f '{{.Id}}' "$img"); want_id=${want_id#sha256:}
  k set image pod/$POD "rcarmy=$img" >/dev/null
  echo "deploying $img: rcarmy restarts in place (restarts $before → …)"
  for _ in $(seq 1 90); do
    sleep 2
    local now ready id_now st
    st=$(k get pod $POD -o jsonpath='{range .status.containerStatuses[?(@.name=="rcarmy")]}{.restartCount} {.ready} {.imageID}{end}')
    read -r now ready id_now <<<"$st"
    if [[ "$now" != "$before" && "$ready" == "true" && "$id_now" == *"$want_id"* ]]; then break; fi
  done
  sleep 2
  local sig res
  # (each grep may match nothing, e.g. after a frozen rcarmy was SIGKILLed: || true, or set -e/pipefail ends deploy
  # right here without the LOGOUT count or the feed update, 2026-11-22)
  sig=$(k logs $POD -c rcarmy --previous --timestamps 2>/dev/null | grep -a "signal: container restart" | tail -1 | cut -d' ' -f1 || true)
  res=$(k logs $POD -c rcarmy --timestamps | grep -a "hot reload: resumed" | head -1 | cut -d' ' -f1 || true)
  k logs $POD -c rcarmy --previous 2>/dev/null | grep -aE "handover" | tail -1 || true
  k logs $POD -c rcarmy | grep -aE "keeper:|hot reload: resumed" | head -2 || true
  if [[ -n "$sig" && -n "$res" ]]; then
    echo "silent gap: $(( $(date -d "$res" +%s) - $(date -d "$sig" +%s) )) s (the server's no-response logout is ~60-70 s)"
  fi
  # (grep -c exits 1 on a count of 0: with set -e/pipefail that silently ended deploy here, skipping the feed update)
  local lo; lo=$(k logs $POD -c rcarmy | grep -ac "server sent LOGOUT" || true)
  echo "server LOGOUTs since the resume: $lo"
  echo "timing: image $((t1 - t0)) s, rollout $(( $(date +%s) - t1 )) s"
  # then the feed, if this pod has one (no sessions in it)
  if [[ -n "$feed" ]]; then k set image pod/$POD "feed=$img" >/dev/null; fi
}

recreate() {
  # a template change that deploy can't make (the keeper, volumes, args): delete the pod. Every bot relogs.
  # Each step must succeed before the pod goes (an apply rejected mid-&&-chain once deleted it anyway, 2026-11-19).
  k apply -f infra/k8s/base/bot-rbac.yaml
  k apply -f "$MANIFEST"
  local strat init; strat=$(k get sts $STS -o jsonpath='{.spec.updateStrategy.type}'); init=$(k get sts $STS -o jsonpath='{.spec.template.spec.initContainers[*].name}')
  [[ "$strat" == OnDelete && "$init" == *keeper* ]] || { echo "template not updated (strategy $strat, init '$init'); pod left alone" >&2; return 1; }
  k delete pod $POD
  for _ in $(seq 1 60); do k get pod $POD >/dev/null 2>&1 && break; sleep 2; done
  k wait --for=condition=Ready pod/$POD --timeout=180s
}

split_rc() {
  # the RC group from swarm (all groups) into its own pod swarm-rc. Order keeps one owner per account: seed swarm-rc's
  # volume, tell swarm to drop rc (its rc bots log out), wait, then create swarm-rc (it logs them in, crafter last).
  local src=swarm-0 t; t=$(mktemp -d)
  k get sts swarm-rc >/dev/null 2>&1 && { echo "swarm-rc exists already" >&2; return 1; }
  echo "1. HideRunners serve the Steels' farm: their Bots move to group steels"
  for b in $(k get bots -l rsarmy.dev/job=hiderunner -o name); do
    k patch "$b" --type=merge -p '{"metadata":{"labels":{"rsarmy.dev/group":"steels"}},"spec":{"group":"steels"}}' >/dev/null
  done
  echo "2. seed swarm-rc's volume from $src (control: groups rc)"
  mkdir -p "$t/s"
  k exec $src -c rcarmy -- sh -c 'cd /app/.tui && tar -cf - --exclude=./metrics --exclude=./rcarmy-resume.json --exclude="*.tmp" --exclude=./triage.json --exclude="./webwalk-paths-*" .' | tar -x -C "$t/s"
  python3 -c "import json,sys; p=sys.argv[1]; d=json.load(open(p)); d['groups']=['rc']; d['kube']=True; d.pop('kube_groups', None); d['reload']=None; d['shutdown']=None; json.dump(d, open(p,'w'), indent=2)" "$t/s/rcarmy-control.json"
  STS=swarm-rc POD=swarm-rc-0 seed_pod
  tar -C "$t/s" -cf - . | k exec -i swarm-seed -- tar -C /state -xf -
  k exec swarm-seed -- sh -c 'echo "$(ls /state | wc -l) files"; grep -c rc /state/rcarmy-control.json || true'
  k delete pod swarm-seed --wait=false >/dev/null
  echo "3. swarm drops rc (its rc bots log out)"
  k exec $src -c rcarmy -- python3 -c "import json; p='/app/.tui/rcarmy-control.json'; d=json.load(open(p)); d['groups']=['fleet','steels','supply']; json.dump(d, open(p,'w'), indent=2)"
  local left=x
  for _ in $(seq 1 60); do
    sleep 3
    left=$(k exec $src -c rcarmy -- python3 -c "
import json; d=json.load(open('/app/.tui/rcarmy.json'))
rc={'Crafter','Runner','Ferry','Miner','BankFerry','Courier','Mule'}
print(sum(1 for r in d['roster'] if r['online'] and r['job'] in rc))")
    echo "   rc bots still online in swarm: $left"; [[ "$left" == 0 ]] && break
  done
  [[ "$left" == 0 ]] || { echo "rc bots still online in swarm after 3 min: not creating swarm-rc" >&2; return 1; }
  echo "4. create swarm-rc"
  k apply -f infra/k8s/base/swarm-rc.yaml
  # (rollout status doesn't work with OnDelete)
  for _ in $(seq 1 60); do k get pod swarm-rc-0 >/dev/null 2>&1 && break; sleep 2; done
  k wait --for=condition=Ready pod/swarm-rc-0 --timeout=180s
  rm -rf "$t"
}

split_group() {
  # move a set of jobs out of swarm into their own group and pod swarm-<group> (split-rc's procedure, generalized,
  # 2026-11-20). Order keeps one owner per account: seed the new pod's volume, relabel the accounts' Bots (swarm sees them
  # as foreign and logs them out), wait until none is online there, then create the pod (it logs them in).
  local group=${1:?usage: split <group>} src=swarm-0 t jobs dst_ctl src_ctl
  case "$group" in
    # the woodcutters (fletching): Woodcutters and the knife Cutler; swarm stops dealing wc sites
    wood) jobs="Woodcutter,Cutler"
          dst_ctl="d['groups']=['wood']; f=d.setdefault('fleet',{}); f['mode']='wood'"
          src_ctl="f=d.setdefault('fleet',{}); f['mode']='nowood'; fs=d.setdefault('feed_sources',[]); u='http://swarm-wood-status:9300/status'; fs.append(u) if u not in fs else None" ;;
    *) echo "unknown group $group (known: wood)" >&2; return 1 ;;
  esac
  local sts=swarm-$group pod=swarm-$group-0
  k get sts "$sts" >/dev/null 2>&1 && { echo "$sts exists already" >&2; return 1; }
  t=$(mktemp -d)
  # (the CRD's group enum must list the group, and swarm must run a binary that lists it: kube_bots.rs `all`)
  k apply -f infra/k8s/base/bot-crd.yaml >/dev/null
  echo "1. the accounts with jobs $jobs in $src"
  k exec $src -c rcarmy -- python3 -c "
import json; d=json.load(open('/app/.tui/rcarmy.json')); jobs=set('$jobs'.split(','))
print('\n'.join(r['name'] for r in d['roster'] if r['job'] in jobs))" > "$t/accounts"
  echo "   $(wc -l < "$t/accounts") accounts"; [[ -s "$t/accounts" ]] || { echo "none: nothing to split" >&2; return 1; }
  echo "2. seed $sts's volume from $src (control: $dst_ctl)"
  mkdir -p "$t/s"
  k exec $src -c rcarmy -- sh -c 'cd /app/.tui && tar -cf - --exclude=./metrics --exclude=./rcarmy-resume.json --exclude="*.tmp" --exclude=./triage.json --exclude="./webwalk-paths-*" .' | tar -x -C "$t/s"
  python3 -c "import json,sys; p=sys.argv[1]; d=json.load(open(p)); d['kube']=True; d.pop('kube_groups', None); d['reload']=None; d['shutdown']=None; d.pop('feed_sources', None); $dst_ctl; json.dump(d, open(p,'w'), indent=2)" "$t/s/rcarmy-control.json"
  STS=$sts POD=$pod seed_pod
  tar -C "$t/s" -cf - . | k exec -i swarm-seed -- tar -C /state -xf -
  k exec swarm-seed -- sh -c 'echo "$(ls /state | wc -l) files"'
  k delete pod swarm-seed --wait=false >/dev/null
  echo "3. relabel their Bots to group $group (swarm logs them out as foreign)"
  while read -r a; do
    b=$(echo "$a" | tr 'A-Z ' 'a-z-')
    k patch "bot/$b" --type=merge -p '{"metadata":{"labels":{"rsarmy.dev/group":"'"$group"'"}},"spec":{"group":"'"$group"'"}}' >/dev/null || echo "   no Bot $b ($a)" >&2
  done < "$t/accounts"
  local left=x
  for _ in $(seq 1 60); do
    sleep 3
    left=$(k exec -i $src -c rcarmy -- python3 -c "
import json; d=json.load(open('/app/.tui/rcarmy.json')); a=set(open('/dev/stdin').read().split('\n'))
print(sum(1 for r in d['roster'] if r['online'] and r['name'] in a))" < "$t/accounts")
    echo "   still online in $src: $left"; [[ "$left" == 0 ]] && break
  done
  [[ "$left" == 0 ]] || { echo "accounts still online in $src after 3 min: not creating $sts" >&2; return 1; }
  echo "4. $src: $src_ctl"
  k exec $src -c rcarmy -- python3 -c "import json; p='/app/.tui/rcarmy-control.json'; d=json.load(open(p)); $src_ctl; json.dump(d, open(p,'w'), indent=2)"
  echo "5. create $sts"
  k apply -f infra/k8s/base/swarm-status.yaml >/dev/null
  k apply -f "infra/k8s/base/$sts.yaml"
  for _ in $(seq 1 60); do k get pod "$pod" >/dev/null 2>&1 && break; sleep 2; done
  k wait --for=condition=Ready "pod/$pod" --timeout=180s
  rm -rf "$t"
}

# the sha tag of the image a pod's rcarmy runs (by image ID: the status's image name may say :dev)
running_sha() {
  local id; id=$(k get pod "$1" -o jsonpath='{.status.containerStatuses[?(@.name=="rcarmy")].imageID}' 2>/dev/null); id=${id##*sha256:}
  [[ -z "$id" ]] && { echo "-"; return; }
  dock image inspect -f '{{range .RepoTags}}{{.}} {{end}}' "$id" 2>/dev/null | tr ' ' '\n' | grep -v ':dev$' | grep . | head -1 | sed 's#.*:##'
}

case "${1:-}" in
  image) shift; image "$@" ;;
  apply) apply ;;
  seed) seed ;;
  cutover) cutover ;;
  deploy) shift; deploy "$@" ;;
  recreate) recreate ;;
  status)
    printf "%-10s %-16s %-16s %s\n" STATEFULSET "POD RUNS" TEMPLATE "READY/RESTARTS"
    for s in $(k get sts -o name | sed 's#statefulset.apps/##' | grep '^swarm'); do
      printf "%-10s %-16s %-16s %s\n" "$s" \
        "$(running_sha "$s-0")" \
        "$(k get sts "$s" -o jsonpath='{.spec.template.spec.containers[?(@.name=="rcarmy")].image}' | sed 's#.*:##')" \
        "$(k get pod "$s-0" -o jsonpath='{.status.containerStatuses[?(@.name=="rcarmy")].ready}/{.status.containerStatuses[?(@.name=="rcarmy")].restartCount}' 2>/dev/null)"
    done ;;
  logs) k logs $POD -c rcarmy --tail "${2:-50}" ;;
  exec) shift; k exec $POD -c rcarmy -- "$@" ;;
  stop) k scale sts $STS --replicas=0 ;;
  split-rc) split_rc ;;
  split) shift; split_group "$@" ;;
  # the web-walking service (infra/k8s/base/webwalk.yaml): apply / seed its cache from the host / roll it to an image
  webwalk-apply) k apply -f infra/k8s/base/webwalk.yaml ;;
  webwalk-seed) k exec -i webwalk-0 -- sh -c 'cat >> /cache/cache.jsonl' < bots/data/webwalk/cache.jsonl && k delete pod webwalk-0 && echo "seeded; restarting to load it" ;;
  webwalk-deploy) shift; sha=${1:-$(git rev-parse --short=12 main)}; dock image inspect "rsarmy/swarm:$sha" >/dev/null 2>&1 || image "$sha"
    k set image sts/webwalk "webwalkd=rsarmy/swarm:$sha" && k rollout status sts/webwalk --timeout=120s ;;
  webwalk-info) k exec webwalk-0 -- python3 -c "import socket,json; s=socket.create_connection(('127.0.0.1',7070)); f=s.makefile('rw'); f.write(json.dumps({'op':'info'})+'\\n'); f.flush(); print(f.readline().strip())" ;;
  # the pod's control file (/app/.tui/rcarmy-control.json, polled every 2 s): merge a JSON object into it, or print it
  ctl) shift
    if [[ $# -eq 0 ]]; then k exec $POD -c rcarmy -- cat /app/.tui/rcarmy-control.json
    else k exec $POD -c rcarmy -- python3 -c "import json,sys; p='/app/.tui/rcarmy-control.json'; d=json.load(open(p))
def merge(a, b):
    for k, v in b.items():
        if isinstance(v, dict) and isinstance(a.get(k), dict): merge(a[k], v)
        else: a[k] = v
merge(d, json.loads(sys.argv[1])); json.dump(d, open(p,'w'), indent=2); print(json.dumps(d, indent=None)[:600])" "$1"; fi ;;
  # any file of the pod's state (/app/.tui/<file>), e.g. rcarmy.json, quest-stuck.jsonl, fixes.jsonl
  state) shift; k exec $POD -c rcarmy -- cat "/app/.tui/${1:-rcarmy.json}" ;;
  *) sed -n 2,11p "$0"; exit 1 ;;
esac
