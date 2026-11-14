#!/usr/bin/env python3
"""Tests for guard-cluster.py. Run: python3 .claude/hooks/test_guard_cluster.py
ALLOW cases are real commands from rsarmy sessions; BLOCK cases are the ways MTG could get hit."""
import json
import os
import subprocess
import sys
import unittest

HOOK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "guard-cluster.py")

ALLOW = [
    "minikube profile list",
    "minikube profile list 2>&1 | grep -E 'minikube|rsarmy'",
    "minikube start --help 2>/dev/null | grep -A2 -E 'ports'",
    "minikube version",
    "minikube status -p rsarmy",
    "minikube -p rsarmy ssh -- df -h",
    'eval "$(minikube -p rsarmy docker-env --shell bash)"; docker images',
    "minikube start -p rsarmy --driver=docker --container-runtime=docker --cpus=10 --memory=24g --ports=127.0.0.1:8888:30888",
    "minikube delete -p rsarmy",
    "minikube stop --profile=rsarmy",
    "kubectl config current-context",
    "kubectl config get-contexts",
    "kubectl config use-context minikube",
    "kubectl kustomize infra/k8s/overlays/dev > /dev/null && echo ok",
    "kubectl version --client",
    "kubectl --context rsarmy -n rsarmy get pods -o wide",
    "kubectl --context=rsarmy apply -k infra/k8s/overlays/dev",
    "kubectl --context rsarmy -n rsarmy logs world-0 -c wait-db | tail -2",
    'k(){ kubectl --context rsarmy -n rsarmy "$@"; }; k get pods; k logs deploy/login | grep -c ECONN',
    "cd /home/mvb/rsarmy && scripts/up.sh",
    "scripts/down.sh --delete --yes > /tmp/x.log 2>&1",
    "docker port minikube",
    "docker port rsarmy | sort",
    "docker ps --filter name=rsarmy-bindtest",
    "docker rm -f rsarmy-bindtest >/dev/null",
    "docker run -d --rm --name rsarmy-dbtest --network rsarmy-test mariadb:11.4",
    "docker network rm rsarmy-test",
    "docker inspect minikube | head",
    "grep -rn kubectl docs/ | head",
    "echo 'kubectl delete ns default'",
    # heredoc bodies are data, not commands
    "cat > .claude/skills/x/SKILL.md <<'EOF'\nkubectl get pods\nminikube delete\nEOF\necho done",
    "git commit -m 'never run minikube delete'",
    "ip -4 addr show | grep inet",
]

BLOCK = [
    "minikube delete",
    "minikube stop",
    "minikube start --cpus=4",
    "minikube profile rsarmy",
    "minikube profile minikube",
    "minikube -p minikube stop",
    "minikube docker-env",
    "eval $(minikube docker-env)",
    "minikube image build -t x .",
    "minikube status && minikube delete -p rsarmy",
    "kubectl get pods",
    "kubectl apply -k infra/k8s/overlays/dev",
    "kubectl --context minikube delete ns default",
    "kubectl delete ns rsarmy",
    "kubectl config use-context rsarmy",
    "kubectl config delete-context minikube",
    "kubectl config set-context --current --namespace=rsarmy",
    'K="kubectl --context rsarmy"; kubectl get pods',
    "cd x && kubectl -n rsarmy get pods",
    "sudo kubectl get nodes",
    "FOO=1 kubectl get pods",
    "timeout 30 kubectl get pods",
    "/usr/local/bin/kubectl get pods",
    "docker rm -f minikube",
    "docker stop minikube",
    "docker exec minikube rm -rf /var/lib",
    "docker container rm minikube",
    "docker volume rm minikube",
    "docker system prune -af",
    "docker image prune -a",
    "echo $(kubectl get pods)",
    "minikube delete --all -p rsarmy",
    "minikube delete -p rsarmy --purge",
    "minikube stop --all",
    "docker rm -f $(docker ps -aq)",
    "docker stop $(docker ps -q)",
    "docker kill `docker ps -q`",
    'docker rm -f "$C"',
]


def run(cmd):
    p = subprocess.run([sys.executable, HOOK], input=json.dumps({"tool_name": "Bash", "tool_input": {"command": cmd}}),
                       capture_output=True, text=True)
    return p.returncode, p.stderr


class GuardTest(unittest.TestCase):
    def test_allow(self):
        for cmd in ALLOW:
            with self.subTest(cmd=cmd):
                rc, err = run(cmd)
                self.assertEqual(rc, 0, f"should ALLOW but blocked: {cmd!r}\n{err}")

    def test_block(self):
        for cmd in BLOCK:
            with self.subTest(cmd=cmd):
                rc, err = run(cmd)
                self.assertEqual(rc, 2, f"should BLOCK but allowed: {cmd!r}")
                self.assertIn("BLOCKED", err)

    def test_non_bash_and_garbage_pass(self):
        p = subprocess.run([sys.executable, HOOK], input=json.dumps({"tool_name": "Edit", "tool_input": {}}), capture_output=True, text=True)
        self.assertEqual(p.returncode, 0)
        p = subprocess.run([sys.executable, HOOK], input="not json", capture_output=True, text=True)
        self.assertEqual(p.returncode, 0)


if __name__ == "__main__":
    unittest.main(verbosity=1)
