#!/usr/bin/env bash
# Minimal test worlds, one per Season 1 feature (docs/factions/features/*.md), in the rsarmy cluster.
# Standalone engine (no login/friend/logger, no DB, saves in an emptyDir, cheats on). Manifest: infra/k8s/testworlds/.
#   scripts/testworld.sh up [feature...]       apply and wait until ready (default: every feature)
#   scripts/testworld.sh image <feature> [content-dir] [engine-dir] [webclient-dir]
#                                              build rsarmy/engine:tw-<feature> from those checkouts (a feature's
#                                              server/content worktree; default: server/content, server/engine) and
#                                              restart its world. Until a feature has its own image, `up` tags
#                                              rsarmy/engine:dev, which is world-0's image. The engine serves the
#                                              bundle committed in its public/client/; with a webclient-dir the
#                                              client is built from that checkout (bun) and used for this image.
#   scripts/testworld.sh forward <feature>     port-forward to the host (foreground): web 18888+10k, game 53594+10k
#   scripts/testworld.sh status                pods, images, ports
#   scripts/testworld.sh down [feature...]     delete (saves are lost; they're tests)
# Always --context rsarmy. Never world-0's ports (8888/43594 on the host).
set -euo pipefail
cd "$(dirname "$0")/.."
FEATURES=(abyss-pouches blast-furnace castle-wars farming slayer)
k() { kubectl --context rsarmy -n rsarmy "$@"; }
dock() { (eval "$(minikube -p rsarmy docker-env --shell bash)"; docker "$@"); }

idx() { local i; for i in "${!FEATURES[@]}"; do [[ "${FEATURES[$i]}" == "$1" ]] && { echo $((i + 1)); return; }; done
        echo "unknown feature '$1' (one of: ${FEATURES[*]})" >&2; exit 2; }
render() { local f=$1 n; n=$(idx "$f")
  sed -e "s/FEATURE/$f/g" -e "s/\"NODE\"/\"$((100 + n))\"/" -e "s#IMAGE#rsarmy/engine:tw-$f#" infra/k8s/testworlds/testworld.yaml; }
pick() { if (($#)); then echo "$@"; else echo "${FEATURES[@]}"; fi; }

case "${1:-}" in
  up) shift
    for f in $(pick "$@"); do
      idx "$f" >/dev/null
      dock image inspect "rsarmy/engine:tw-$f" >/dev/null 2>&1 || { dock tag rsarmy/engine:dev "rsarmy/engine:tw-$f"; echo "tw-$f: tagged from rsarmy/engine:dev (world-0's image)"; }
      render "$f" | k apply -f - >/dev/null
    done
    for f in $(pick "$@"); do
      k rollout status "deploy/tw-$f" --timeout=180s >/dev/null && echo "tw-$f: ready (in-cluster tw-$f:43594)"
    done ;;
  image) shift; f=${1:?feature}; idx "$f" >/dev/null
    content=${2:-server/content}; engine=${3:-server/engine}
    ctx=$(mktemp -d); trap 'rm -rf "$ctx"' EXIT
    mkdir -p "$ctx/server" "$ctx/infra/docker"
    rsync -a --exclude .git --exclude node_modules --exclude 'data/players' --exclude 'data/pack' --exclude 'data/config/world.json' --exclude '*.sqlite' "$engine/" "$ctx/server/engine/"
    rsync -a --exclude .git "$content/" "$ctx/server/content/"
    if [[ -n "${4:-}" ]]; then
      (cd "$4" && { [[ -d node_modules ]] || bun install >/dev/null; } && bun run build >/dev/null)
      cp "$4/out/client.js" "$4/out/ondemandworker.js" "$ctx/server/engine/public/client/"
      echo "webclient bundle from $4"
    fi
    cp infra/docker/engine.Dockerfile infra/docker/entrypoint.sh "$ctx/infra/docker/"
    echo "building rsarmy/engine:tw-$f (content $content, engine $engine; $(du -sh "$ctx" | cut -f1))"
    dock build -q -f "$ctx/infra/docker/engine.Dockerfile" -t "rsarmy/engine:tw-$f" "$ctx"
    if k get "deploy/tw-$f" >/dev/null 2>&1; then k rollout restart "deploy/tw-$f" >/dev/null; k rollout status "deploy/tw-$f" --timeout=180s; fi ;;
  forward) shift; f=${1:?feature}; n=$(idx "$f")
    echo "tw-$f: web http://localhost:$((18888 + 10 * n))/rs2.cgi  game localhost:$((53594 + 10 * n))  (Ctrl-C to stop)"
    k port-forward --address 127.0.0.1 "svc/tw-$f" "$((18888 + 10 * n)):8888" "$((53594 + 10 * n)):43594" ;;
  status)
    k get deploy,pods -l app=testworld -o wide 2>/dev/null | sed 's/  */ /g'
    for f in "${FEATURES[@]}"; do n=$(idx "$f"); id=$(dock image inspect -f '{{.Id}}' "rsarmy/engine:tw-$f" 2>/dev/null | cut -c8-19 || true)
      echo "tw-$f: image ${id:-none}, forward ports web $((18888 + 10 * n)) game $((53594 + 10 * n))"; done ;;
  down) shift
    for f in $(pick "$@"); do idx "$f" >/dev/null; render "$f" | k delete --ignore-not-found -f - >/dev/null; echo "tw-$f: deleted"; done ;;
  *) sed -n '2,16p' "$0"; exit 2 ;;
esac
