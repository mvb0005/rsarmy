#!/usr/bin/env bash
# The ops jobs in the cluster (infra/k8s/ops/, docs/K8S.md "Ops jobs"): CronJobs works-sync, steward, site-chronicle,
# board-poster (suspended until ops-llm exists) and the recorder Deployment. They replaced the host crontab and the
# rsarmy-recorder systemd unit (2026-11-28).
#   scripts/ops.sh image [ops|recorder|llm|all] [sha]   build rsarmy/ops (a clean `git archive` of <sha>, default HEAD,
#                                  plus the host's kubectl), rsarmy/recorder (on ops) or rsarmy/ops-llm (on ops, plus the
#                                  host's Claude Code binary) in the rsarmy node's docker, tagged :<sha> and :dev.
#                                  Default: ops + recorder. Commit first: the image is the commit, not the tree.
#   scripts/ops.sh secrets         the Secret ops-keys from the host's ~/.config/rsarmy/* (board/role keys, camera.pass);
#                                  values are never printed
#   scripts/ops.sh llm-secret [FILE]   the Secret ops-llm: CLAUDE_CODE_OAUTH_TOKEN (`claude setup-token`) from FILE
#                                  (default ~/.config/rsarmy/claude-oauth-token), or stdin when piped
#   scripts/ops.sh seed            copy the host's state (~/.local/state/rsarmy: stamps, steward records, recorder.json,
#                                  the posters' logs) onto the ops-state PVC; files already there are kept
#   scripts/ops.sh apply [--restart]   apply infra/k8s/ops (--restart: also roll the recorder onto a new :dev image;
#                                  it kills a running shoot, so check `status` first)
#   scripts/ops.sh status          CronJobs (last run), recent Jobs, the recorder pod
#   scripts/ops.sh logs <cronjob|recorder> [n]   the latest Job's log (or the recorder's last n lines)
#   scripts/ops.sh run <cronjob> [args...]       a one-shot Job from the CronJob (args appended to its command, e.g.
#                                  `run board-poster --dry-run`); waits and prints its log
#   scripts/ops.sh suspend|resume <cronjob>
# Always context rsarmy.
set -euo pipefail
cd "$(dirname "$0")/.."
k() { kubectl --context rsarmy -n rsarmy "$@"; }
dock() { (eval "$(minikube -p rsarmy docker-env --shell bash)"; docker "$@"); }
STATE=$HOME/.local/state/rsarmy
KEYS=$HOME/.config/rsarmy

image() {
  local what=${1:-default} sha=${2:-$(git rev-parse --short=12 HEAD)} ctx
  ctx=$(mktemp -d); trap "rm -rf '$ctx'" RETURN
  # recorder/llm sit on rsarmy/ops:<sha>: build it first when this sha has none
  if [[ $what == ops || $what == default || $what == all ]] || ! dock image inspect "rsarmy/ops:$sha" >/dev/null 2>&1; then
    mkdir -p "$ctx/ops/app"
    git archive "$sha" bots/tools bots/data bots/crates/swarm/src/architect.rs bots/crates/swarm/src/fleet.rs bots/crates/swarm/src/chatmarket.rs docs scripts infra/k8s | tar -x -C "$ctx/ops/app"
    cp "$(command -v kubectl)" "$ctx/ops/kubectl"
    git show "$sha:infra/docker/ops.Dockerfile" > "$ctx/ops/Dockerfile"
    echo "building rsarmy/ops:$sha ($(du -sh "$ctx/ops" | cut -f1))"
    dock build -q --build-arg RSARMY_SHA="$sha" -t "rsarmy/ops:$sha" -t rsarmy/ops:dev "$ctx/ops"
  fi
  if [[ $what == recorder || $what == default || $what == all ]]; then
    mkdir -p "$ctx/rec" && git show "$sha:infra/docker/recorder.Dockerfile" > "$ctx/rec/Dockerfile"
    echo "building rsarmy/recorder:$sha on rsarmy/ops:$sha"
    dock build -q --build-arg OPS="rsarmy/ops:$sha" -t "rsarmy/recorder:$sha" -t rsarmy/recorder:dev "$ctx/rec"
  fi
  if [[ $what == llm || $what == all ]]; then
    mkdir -p "$ctx/llm" && git show "$sha:infra/docker/ops-llm.Dockerfile" > "$ctx/llm/Dockerfile"
    cp -L "$HOME/.local/bin/claude" "$ctx/llm/claude"
    echo "building rsarmy/ops-llm:$sha on rsarmy/ops:$sha (claude $("$ctx/llm/claude" --version 2>/dev/null | head -1))"
    dock build -q --build-arg OPS="rsarmy/ops:$sha" -t "rsarmy/ops-llm:$sha" -t rsarmy/ops-llm:dev "$ctx/llm"
  fi
  echo "built $what at $sha"
}

secrets() {
  [[ -d $KEYS ]] || { echo "no $KEYS" >&2; exit 1; }
  local args=() f
  for f in "$KEYS"/*; do [[ -f $f ]] && args+=("--from-file=$(basename "$f")=$f"); done
  k create secret generic ops-keys "${args[@]}" --dry-run=client -o yaml | k apply -f - >/dev/null
  echo "secret ops-keys: $(k get secret ops-keys -o jsonpath='{.data}' | python3 -c 'import json,sys; print(" ".join(sorted(json.load(sys.stdin))))')"
}

llm_secret() {
  local f=${1:-$HOME/.config/rsarmy/claude-oauth-token} t
  if [[ -f $f ]]; then t=$(tr -d '[:space:]' < "$f")
  elif [[ ! -t 0 ]]; then t=$(cat | tr -d '[:space:]')
  else echo "no token: put the \`claude setup-token\` output in $f (chmod 600), or pipe it in" >&2; exit 1; fi
  [[ -n $t ]] || { echo "empty token in ${f}" >&2; exit 1; }
  printf %s "$t" | k create secret generic ops-llm --from-file=CLAUDE_CODE_OAUTH_TOKEN=/dev/stdin --dry-run=client -o yaml | k apply -f - >/dev/null
  echo "secret ops-llm: set (${#t} chars)"
}

seed() {
  k apply -f infra/k8s/ops/state.yaml >/dev/null
  k delete pod ops-seed --ignore-not-found --wait=true >/dev/null
  k run ops-seed --image=rsarmy/ops:dev --image-pull-policy=IfNotPresent --restart=Never --overrides='{"spec":{"securityContext":{"runAsUser":1000,"fsGroup":1000},"volumes":[{"name":"s","persistentVolumeClaim":{"claimName":"ops-state"}}],"containers":[{"name":"ops-seed","image":"rsarmy/ops:dev","command":["sleep","300"],"volumeMounts":[{"name":"s","mountPath":"/state"}]}]}}' >/dev/null
  k wait --for=condition=Ready pod/ops-seed --timeout=120s >/dev/null
  local files=() f
  for f in architect-stamps.json recorder.json architect.jsonl board-poster.jsonl "$STATE"/steward-*.json; do
    f=$(basename "$f"); [[ -f $STATE/$f ]] && files+=("$f")
  done
  tar -C "$STATE" -cf - "${files[@]}" | k exec -i ops-seed -- tar -xkf - -C /state 2>&1 | grep -v "Cannot open: File exists\|Exiting with failure" || true
  k exec ops-seed -- ls -la /state
  k delete pod ops-seed --wait=false >/dev/null
}

apply() {
  k apply -k infra/k8s/ops
  [[ ${1:-} == --restart ]] && k rollout restart deploy/recorder && k rollout status deploy/recorder --timeout=180s
  return 0
}

status() {
  k get cronjobs -l app.kubernetes.io/component=ops
  echo; k get jobs -l app.kubernetes.io/component=ops --sort-by=.metadata.creationTimestamp 2>/dev/null | tail -8
  echo; k get deploy,pods -l app=recorder -o wide
}

latest_job() { k get jobs -l "app=$1" --sort-by=.metadata.creationTimestamp -o name | tail -1; }

logs() {
  local what=${1:?cronjob or recorder} n=${2:-100}
  if [[ $what == recorder ]]; then k logs deploy/recorder --tail="$n"; return; fi
  local j; j=$(latest_job "$what"); [[ -n $j ]] || { echo "no Job for $what yet" >&2; exit 1; }
  echo "== $j"; k logs "$j" --tail="$n"
}

run() {
  local cj=${1:?cronjob}; shift
  local name; name="$cj-run-$(date +%s)"
  k create job --from="cronjob/$cj" "$name" --dry-run=client -o json \
    | python3 -c 'import json,sys; j=json.load(sys.stdin); c=j["spec"]["template"]["spec"]["containers"][0]
c["args"]=(c.get("args") or [])+sys.argv[1:]; print(json.dumps(j))' "$@" \
    | k apply -f - >/dev/null
  echo "job/$name started$( (($#)) && echo " (args +$*)")"
  local s
  for _ in $(seq 1 300); do
    s=$(k get job "$name" -o jsonpath='{.status.succeeded}/{.status.failed}')
    [[ $s == 1/* || $s == */1 ]] && break
    sleep 2
  done
  k logs "job/$name" --tail=200 || true
  echo "job/$name: $([[ $s == 1/* ]] && echo succeeded || echo "FAILED ($s)")"
  [[ $s == 1/* ]]
}

case "${1:-}" in
  image) shift; image "$@" ;;
  secrets) secrets ;;
  llm-secret) shift; llm_secret "$@" ;;
  seed) seed ;;
  apply) shift; apply "$@" ;;
  status) status ;;
  logs) shift; logs "$@" ;;
  run) shift; run "$@" ;;
  suspend|resume) k patch cronjob "${2:?cronjob}" -p "{\"spec\":{\"suspend\":$([[ $1 == suspend ]] && echo true || echo false)}}" ;;
  *) sed -n 2,23p "$0"; exit 1 ;;
esac
