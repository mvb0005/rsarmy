#!/usr/bin/env bash
# Bring up the rsarmy stack in minikube profile `rsarmy`. Idempotent: safe to re-run.
#  1. create/start the `rsarmy` profile (never touches the default `minikube` profile = MTG site)
#  2. build rsarmy/engine:dev inside the rsarmy node's docker
#  3. kubectl apply -k infra/k8s/overlays/dev, run the DB migration, wait for rollout
#  4. check access on the published host ports
#
# Env knobs:
#   RSARMY_BIND   comma-separated host IPs to publish ports on (default: 127.0.0.1 + Tailscale IP)
#   RSARMY_CPUS / RSARMY_MEM / RSARMY_DISK   cluster size (see docs/K8S.md budget)
#   SKIP_BUILD=1  skip the image build
set -euo pipefail
cd "$(dirname "$0")/.."

PROFILE=rsarmy
CTX=rsarmy
NS=rsarmy
OVERLAY=infra/k8s/overlays/dev
source scripts/lib/host-env.sh         # TS_IP (docker binds IPs, not names), TS_NAME (for URLs); scripts/local.env
BIND="${RSARMY_BIND:-127.0.0.1,$TS_IP}"
# host port : NodePort  (--ports is fixed at cluster creation; see docs/DECISIONS.md)
PORT_MAP=(8888:30888 43594:30594 8899:30899)

k() { kubectl --context "$CTX" -n "$NS" "$@"; }
log() { printf '\033[1;36m[up]\033[0m %s\n' "$*"; }

# minikube start switches kubectl's current context. Always give the user's (MTG) context back,
# even if anything below fails.
prev_ctx=$(kubectl config current-context 2>/dev/null || true)
restore_ctx() {
    local now; now=$(kubectl config current-context 2>/dev/null || true)
    if [[ -n "$prev_ctx" && "$now" != "$prev_ctx" ]]; then
        kubectl config use-context "$prev_ctx" >/dev/null && log "restored kubectl context: $prev_ctx"
    fi
}
trap restore_ctx EXIT

# ---------- 1. cluster ----------
status=$(minikube status -p "$PROFILE" --format '{{.Host}}/{{.APIServer}}' 2>/dev/null || true)
if [[ "$status" != "Running/Running" ]]; then
    ports=()
    IFS=',' read -ra ips <<<"$BIND"
    for ip in "${ips[@]}"; do for m in "${PORT_MAP[@]}"; do ports+=("$ip:$m"); done; done
    if [[ -z "${RSARMY_BIND:-}" ]] && { [[ -z "$TS_IP" ]] || ! ip -4 addr show | grep -q "inet ${TS_IP}/"; }; then
        echo "Tailscale IP ${TS_IP:-(none found)} is not on any interface; docker can't publish on it. Is Tailscale up? (or set TS_IP in scripts/local.env)" >&2
        exit 1
    fi
    log "starting minikube profile $PROFILE (was: ${status:-absent}); publishing ${ports[*]}"
    # Flags only apply on first creation; on an existing stopped profile minikube reuses its config.
    minikube start -p "$PROFILE" --driver=docker --container-runtime=docker \
        --cpus="${RSARMY_CPUS:-10}" --memory="${RSARMY_MEM:-24g}" --disk-size="${RSARMY_DISK:-60g}" \
        --ports="$(IFS=,; echo "${ports[*]}")"
    restore_ctx
fi

# ---------- 2. image ----------
if [[ "${SKIP_BUILD:-0}" != 1 ]]; then
    # The live world ships only what the bots have earned: server/{engine,content} must be clean checkouts of `release`
    # (docs/DEVELOPMENT.md "Release branch"; integration is `rsarmy` in wt/<repo>-rsarmy, features in wt/content-<f>).
    for r in engine content; do
        b=$(git -C "server/$r" branch --show-current)
        [[ "$b" == release ]] || { echo "up.sh: server/$r is on '$b', not 'release'; the world builds only from release" >&2; exit 1; }
        [[ -z "$(git -C "server/$r" status --porcelain --untracked-files=no)" ]] || { echo "up.sh: server/$r has uncommitted changes" >&2; exit 1; }
    done
    log "building rsarmy/engine:dev inside the $PROFILE node (engine $(git -C server/engine rev-parse --short HEAD), content $(git -C server/content rev-parse --short HEAD))"
    before=$( (eval "$(minikube -p "$PROFILE" docker-env --shell bash)"; docker image inspect -f '{{.Id}}' rsarmy/engine:dev 2>/dev/null) || true)
    (
        eval "$(minikube -p "$PROFILE" docker-env --shell bash)"
        DOCKER_BUILDKIT=1 docker build -f infra/docker/engine.Dockerfile -t rsarmy/engine:dev .
    )
    after=$( (eval "$(minikube -p "$PROFILE" docker-env --shell bash)"; docker image inspect -f '{{.Id}}' rsarmy/engine:dev) )
    [[ "$before" != "$after" ]] && IMAGE_CHANGED=1 || IMAGE_CHANGED=0
else
    IMAGE_CHANGED=0
fi

# ---------- 3. deploy ----------
# Only restart if engine workloads were already running an older image (not on a fresh create).
had_world=0; k get sts/world >/dev/null 2>&1 && had_world=1
log "applying $OVERLAY"
# Jobs are immutable; drop the old migration job so apply re-creates (and re-runs) it.
kubectl --context "$CTX" get ns "$NS" >/dev/null 2>&1 && k delete job db-migrate --ignore-not-found --wait=true >/dev/null
kubectl --context "$CTX" apply -k "$OVERLAY"

if [[ "$IMAGE_CHANGED" == 1 && "$had_world" == 1 ]]; then
    log "image changed: restarting engine workloads"
    k rollout restart deploy/login deploy/friend deploy/logger sts/world >/dev/null 2>&1 || true
fi

log "waiting for db"
k rollout status sts/db --timeout=300s
log "waiting for migration"
k wait --for=condition=complete job/db-migrate --timeout=300s
log "waiting for login/friend/logger/world"
for w in deploy/login deploy/friend deploy/logger sts/world; do k rollout status "$w" --timeout=300s; done

# ---------- 4. access ----------
k get pods -o wide
IFS=',' read -ra ips <<<"$BIND"
rc=0
# The pod turns Ready a few seconds before the web listener accepts (seen twice on 2026-11-14), so retry ~30 s.
for ip in "${ips[@]}"; do
    ok=1
    for _ in $(seq 10); do scripts/check-access.sh "$ip" >/dev/null 2>&1 && { ok=0; break; }; sleep 3; done
    scripts/check-access.sh "$ip" || ok=1
    [[ $ok = 0 ]] || rc=1
done
log "webclient (from the MBP): http://$TS_NAME:8888/rs2.cgi"
exit $rc
