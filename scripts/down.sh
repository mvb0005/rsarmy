#!/usr/bin/env bash
# Tear down the rsarmy stack. Only ever touches profile/context `rsarmy`.
#   scripts/down.sh            delete workloads + services in ns rsarmy; KEEP PVCs (DB data) and the cluster
#   scripts/down.sh --stop     ...and stop the rsarmy minikube node (minikube stop -p rsarmy)
#   scripts/down.sh --purge    delete ns rsarmy INCLUDING PVCs (asks for confirmation; --yes skips)
#   scripts/down.sh --delete   minikube delete -p rsarmy (whole cluster; asks; --yes skips)
set -euo pipefail
cd "$(dirname "$0")/.."

PROFILE=rsarmy
CTX=rsarmy
NS=rsarmy
mode=workloads; yes=0
for a in "$@"; do
    case "$a" in
        --stop) mode=stop ;; --purge) mode=purge ;; --delete) mode=delete ;; --yes|-y) yes=1 ;;
        *) echo "unknown arg: $a" >&2; exit 2 ;;
    esac
done
log() { printf '\033[1;35m[down]\033[0m %s\n' "$*"; }
confirm() { [[ $yes == 1 ]] && return 0; read -r -p "$1 [y/N] " r; [[ "$r" == y || "$r" == Y ]]; }

if [[ $mode == delete ]]; then
    confirm "minikube delete -p $PROFILE (all rsarmy data)?" || exit 1
    minikube delete -p "$PROFILE"
    exit 0
fi

if ! minikube status -p "$PROFILE" >/dev/null 2>&1; then
    log "profile $PROFILE not running; nothing to do"
    exit 0
fi

if [[ $mode == purge ]]; then
    confirm "delete namespace $NS including PVCs?" || exit 1
    kubectl --context "$CTX" delete ns "$NS" --ignore-not-found --wait=true
    exit 0
fi

if kubectl --context "$CTX" get ns "$NS" >/dev/null 2>&1; then
    log "deleting workloads in $NS (PVCs kept)"
    kubectl --context "$CTX" -n "$NS" delete sts,deploy,job,svc,configmap,secret \
        -l app.kubernetes.io/part-of=rsarmy --ignore-not-found --wait=true
fi

if [[ $mode == stop ]]; then
    log "stopping minikube profile $PROFILE"
    minikube stop -p "$PROFILE"
fi
