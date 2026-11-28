# The ops jobs (infra/k8s/ops/, docs/K8S.md "Ops jobs"): works sync, the stewards, the chronicle push, the board poster.
# Python 3 + kubectl + a clean `git archive` of the repo files the tools read at runtime (bots/tools, bots/data, the
# steward's item table in architect.rs, docs/ for the canon and personas, scripts/, infra/k8s/). No Rust toolchain.
# Built by scripts/ops.sh image (context: app/ = the archive, kubectl = the host's kubectl binary).
# kubectl in a pod: /etc/rsarmy/kubeconfig names its one context `rsarmy` (the in-cluster API server, the pod's
# ServiceAccount token), so every tool's hard-coded `kubectl --context rsarmy` works unchanged.
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends python3 python3-yaml ca-certificates util-linux bash \
    && rm -rf /var/lib/apt/lists/*
COPY kubectl /usr/local/bin/kubectl
RUN mkdir -p /etc/rsarmy && printf '%s\n' \
    'apiVersion: v1' 'kind: Config' 'current-context: rsarmy' \
    'clusters: [{name: in-cluster, cluster: {server: "https://kubernetes.default.svc", certificate-authority: /var/run/secrets/kubernetes.io/serviceaccount/ca.crt}}]' \
    'users: [{name: ops, user: {tokenFile: /var/run/secrets/kubernetes.io/serviceaccount/token}}]' \
    'contexts: [{name: rsarmy, context: {cluster: in-cluster, user: ops, namespace: rsarmy}}]' > /etc/rsarmy/kubeconfig \
    && useradd -u 1000 -m -d /home/ops ops \
    && mkdir -p /home/ops/.local/state/rsarmy /home/ops/.config/rsarmy && chown -R ops:ops /home/ops
COPY app/ /app/
ARG RSARMY_SHA=unknown
LABEL rsarmy.sha=${RSARMY_SHA}
ENV KUBECONFIG=/etc/rsarmy/kubeconfig HOME=/home/ops PYTHONUNBUFFERED=1 RSARMY_SHA=${RSARMY_SHA}
USER 1000
WORKDIR /app
