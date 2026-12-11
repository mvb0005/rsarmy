#!/usr/bin/env bash
# Ship the spectate dashboard (overseer/web: page + world map) WITHOUT touching the game server.
#  1. bun build the webclient (mapview.js; the engine's client.js in out/ is rebuilt too but not deployed)
#  2. build rsarmy/spectate-web:dev inside the rsarmy node's docker
#  3. kubectl apply ONLY infra/k8s/base/spectate-web.yaml, roll that Deployment if the image changed
#  4. check http://127.0.0.1:8899 and the Tailscale IP
# world-0, login, friend, logger and the DB are never applied, restarted or rebuilt here.
#
# Env: SKIP_BUNDLE=1 skips step 1 (reuse server/webclient/out/mapview.js).
set -euo pipefail
cd "$(dirname "$0")/.."

PROFILE=rsarmy
CTX=rsarmy
NS=rsarmy
source scripts/lib/host-env.sh   # TS_IP, TS_NAME; scripts/local.env
MANIFEST=infra/k8s/base/spectate-web.yaml

k() { kubectl --context "$CTX" -n "$NS" "$@"; }
log() { printf '\033[1;35m[spectate-web]\033[0m %s\n' "$*"; }

# the manifest must only contain the site (guards against someone adding world objects to it): every object is
# spectate-web, except the media volume spectate-web-media
kinds=$(grep -E '^  name: ' "$MANIFEST" | sort -u | awk '{print $2}' | tr '\n' ' ')
[[ "$kinds" == "spectate-web " || "$kinds" == "spectate-web spectate-web-media " ]] || { echo "refusing: $MANIFEST names objects other than spectate-web(-media): $kinds" >&2; exit 1; }
[[ -f server/engine/data/pack/mapview/worldmap.jag ]] || { echo "missing server/engine/data/pack/mapview/worldmap.jag (boot the engine once locally to pack it)" >&2; exit 1; }

if [[ "${SKIP_BUNDLE:-0}" != 1 ]]; then
    log "building the webclient bundle (mapview.js)"
    (cd server/webclient && bun run build >/dev/null)
fi
[[ -f server/webclient/out/mapview.js ]] || { echo "missing server/webclient/out/mapview.js" >&2; exit 1; }

log "building rsarmy/spectate-web:dev inside the $PROFILE node"
before=$( (eval "$(minikube -p "$PROFILE" docker-env --shell bash)"; docker image inspect -f '{{.Id}}' rsarmy/spectate-web:dev 2>/dev/null) || true)
(
    eval "$(minikube -p "$PROFILE" docker-env --shell bash)"
    DOCKER_BUILDKIT=1 docker build -q -f infra/docker/spectate-web.Dockerfile -t rsarmy/spectate-web:dev . >/dev/null
)
after=$( (eval "$(minikube -p "$PROFILE" docker-env --shell bash)"; docker image inspect -f '{{.Id}}' rsarmy/spectate-web:dev) )

world_before=$(k get pod world-0 -o jsonpath='{.metadata.uid}' 2>/dev/null || true)
k apply -f "$MANIFEST"
if [[ -n "$before" && "$before" != "$after" ]]; then
    log "image changed: rolling spectate-web"
    k rollout restart deploy/spectate-web >/dev/null
fi
k rollout status deploy/spectate-web --timeout=120s
world_after=$(k get pod world-0 -o jsonpath='{.metadata.uid}' 2>/dev/null || true)
[[ "$world_before" == "$world_after" ]] && log "world-0 untouched (pod uid ${world_after:-none})" || log "WARNING: world-0 pod changed during this run (not by this script)"

# a brand-new NodePort takes a few seconds to be wired after rollout (first deploy: connection reset)
for ip in 127.0.0.1 ${TS_IP:+"$TS_IP"}; do
    ok=0
    for _ in $(seq 15); do
        if curl -fsS -m 5 "http://$ip:8899/healthz" >/dev/null 2>&1 && curl -fsS -m 5 "http://$ip:8899/spectate/world" >/dev/null 2>&1; then ok=1; break; fi
        sleep 1
    done
    if [[ $ok == 1 ]]; then
        log "OK  http://$ip:8899/  (page + JSON proxy)"
    else
        log "FAIL http://$ip:8899/"
        exit 1
    fi
done
log "site: http://$TS_NAME:8899/   (dashboard: /spectate, map: /spectate?view=map)"
