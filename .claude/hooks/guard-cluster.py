#!/usr/bin/env python3
"""PreToolUse(Bash) guard: keep commands away from the user's MTG minikube profile.

The default `minikube` profile/context on this host runs the user's MTG site. rsarmy must only ever touch
profile/context `rsarmy`. This hook blocks (exit 2, reason on stderr) Bash commands that could reach MTG:

  minikube  any subcommand without `-p rsarmy` / `--profile rsarmy` (except version/help/`profile list`);
            `minikube profile <name>` (switches the active profile) is always blocked.
  kubectl   anything without `--context rsarmy`, except local-only commands (kustomize, completion,
            version --client, --help) and read-only `config` subcommands. `config use-context` is allowed
            only to `rsarmy` (the default context since 2026-11-21, user) or `minikube`.
  minikube  `--all` / `--purge` are always blocked (they reach every profile / all of ~/.minikube).
  docker    destructive verbs or exec on the `minikube` container/network/volume, or on targets built from
            $(...)/`...`/$VAR; any `prune`
            (it would sweep MTG images/volumes too).

It's a safety net, not a sandbox: `sh -c '...'` or variables holding commands aren't analysed. Scripts under
scripts/ are trusted (they target rsarmy explicitly) and pass because their command word is the script.
Tests: python3 .claude/hooks/test_guard_cluster.py
"""
import json
import os
import re
import shlex
import sys

TARGET = "rsarmy"
MTG = "minikube"
WRAPPERS = {"sudo", "time", "exec", "command", "env", "nohup", "nice", "timeout", "watch", "xargs",
            "then", "do", "else", "elif", "if", "while", "until", "!", "{", "}"}
SEPARATORS = {";", "&&", "||", "|", "&", "(", ")", ";;", "|&"}
KUBECTL_LOCAL = {"kustomize", "completion", "help", "plugin"}
KUBECTL_CONFIG_READ = {"current-context", "get-contexts", "get-clusters", "get-users", "view"}
MINIKUBE_ANY = {"version", "help", "update-check", "completion"}
DOCKER_DESTRUCTIVE = {"stop", "rm", "kill", "restart", "pause", "unpause", "update", "rename", "exec",
                      "commit", "cp", "attach", "start"}


def strip_heredocs(cmd: str) -> str:
    """Drop heredoc bodies: their text is data (e.g. a doc that mentions kubectl), not commands."""
    out, lines, i = [], cmd.split("\n"), 0
    while i < len(lines):
        line = lines[i]
        out.append(line)
        delims = re.findall(r"<<(-?)\s*(['\"]?)([A-Za-z_][\w-]*)\2", line)
        i += 1
        for dash, _q, d in delims:
            while i < len(lines):
                body = lines[i].strip() if dash else lines[i]
                i += 1
                if body == d:
                    break
    return "\n".join(out)


def tokenize(cmd: str):
    cmd = cmd.replace("\\\n", " ").replace("\n", " ; ")
    try:
        lex = shlex.shlex(cmd, posix=True, punctuation_chars=";&|()")
        lex.whitespace_split = True
        lex.commenters = "#"
        return list(lex)
    except ValueError:  # unbalanced quotes etc.: fall back to a crude split
        return re.findall(r"&&|\|\||[;&|()]|[^\s;&|()]+", cmd)


def segments(tokens):
    seg = []
    for t in tokens:
        if t in SEPARATORS:
            if seg:
                yield seg
            seg = []
        else:
            seg.append(t)
    if seg:
        yield seg


def command_word(seg):
    i = 0
    while i < len(seg):
        t = seg[i]
        if t in WRAPPERS or re.match(r"^[A-Za-z_]\w*=", t):
            i += 1
            # timeout 30 / nice -n 5 style numeric args
            while i < len(seg) and re.match(r"^-?[\w.]+$", seg[i]) and seg[i - 1] in {"timeout", "nice", "-n"} and seg[i][0].isdigit():
                i += 1
            continue
        return os.path.basename(t), seg[i + 1:]
    return None, []


def opt_value(args, short, long_):
    """Value of -p X / -pX / --profile X / --profile=X (last one wins); None if absent."""
    val = None
    for i, a in enumerate(args):
        if long_ and a == long_ and i + 1 < len(args):
            val = args[i + 1]
        elif long_ and a.startswith(long_ + "="):
            val = a.split("=", 1)[1]
        elif short and a == short and i + 1 < len(args):
            val = args[i + 1]
        elif short and a.startswith(short) and len(a) > len(short) and not a.startswith("--"):
            val = a[len(short):]
    return val


def positionals(args, takes_value):
    out, skip = [], False
    for a in args:
        if skip:
            skip = False
            continue
        if a.startswith("-"):
            if a in takes_value:
                skip = True
            continue
        out.append(a)
    return out


def check_minikube(args):
    if any(a in ("--help", "-h") for a in args):
        return None
    if any(a in ("--all", "--purge") or a.startswith(("--all=", "--purge=")) for a in args):
        return ("minikube `--all`/`--purge` reach past the named profile (every profile / the whole ~/.minikube, "
                "including the user's MTG site). Never use them; target `-p rsarmy` only.")
    pos = positionals(args, {"-p", "--profile", "-n", "--node", "--format", "-o", "--output"})
    sub = pos[0] if pos else ""
    if sub in MINIKUBE_ANY:
        return None
    if sub == "profile":
        if len(pos) > 1 and pos[1] == "list":
            return None
        return "`minikube profile <name>` switches the active profile away from the user's MTG site; never run it. Pass `-p rsarmy` to each command instead."
    prof = opt_value(args, "-p", "--profile")
    if prof != TARGET:
        return (f"minikube command without `-p {TARGET}` (got profile {prof!r}). The default profile is the user's MTG "
                f"site; every minikube command here must target `-p {TARGET}`.")
    return None


def check_kubectl(args):
    if any(a in ("--help", "-h") for a in args):
        return None
    pos = positionals(args, {"--context", "-n", "--namespace", "-o", "--output", "-l", "--selector", "-c",
                             "--container", "-f", "--filename", "-k", "--kustomize", "--kubeconfig", "--timeout"})
    sub = pos[0] if pos else ""
    if sub in KUBECTL_LOCAL:
        return None
    if sub == "version" and "--client" in args:
        return None
    if sub == "config":
        csub = pos[1] if len(pos) > 1 else ""
        if csub in KUBECTL_CONFIG_READ:
            return None
        # the user made rsarmy the default context (2026-11-21); minikube stays allowed (the user's MTG workflow)
        if csub == "use-context" and len(pos) > 2 and pos[2] in (MTG, TARGET):
            return None
        return (f"`kubectl config {csub}` can change or break kubeconfig contexts (the `{MTG}` context is the "
                f"user's MTG site). Only read-only config commands and `use-context {TARGET}|{MTG}` are allowed; target "
                f"rsarmy with `--context {TARGET}` per command instead.")
    ctx = opt_value(args, None, "--context")
    if ctx != TARGET:
        return (f"kubectl without `--context {TARGET}` (got {ctx!r}) would hit the current context, which is the "
                f"user's MTG site. Add `--context {TARGET}` (zsh tip: k(){{ kubectl --context {TARGET} -n rsarmy \"$@\"; }}).")
    return None


def check_docker(args):
    pos = [a for a in args if not a.startswith("-")]
    if not pos:
        return None
    verbs = pos[:2]
    if "prune" in verbs:
        return "`docker ... prune` would also sweep the MTG site's images/volumes on this host. Ask the user, and remove specific rsarmy objects by name instead."
    destructive = any(v in DOCKER_DESTRUCTIVE for v in verbs) or (verbs[0] in {"network", "volume", "container"} and len(verbs) > 1 and verbs[1] in {"rm", "remove", "disconnect", *DOCKER_DESTRUCTIVE})
    if destructive and any(a.startswith("$") or "`" in a for a in args):
        return ("destructive docker command whose targets come from a substitution or variable (e.g. `docker rm -f $(docker ps -aq)`) "
                "would hit the MTG node container, atm10 and immich too. Name the rsarmy containers explicitly.")
    if any(v in DOCKER_DESTRUCTIVE for v in verbs) or (verbs[0] in {"network", "volume", "container"} and len(verbs) > 1 and verbs[1] in {"rm", "remove", "disconnect", *DOCKER_DESTRUCTIVE}):
        if MTG in pos[1:]:
            return f"docker command targeting the `{MTG}` container/network/volume, which is the user's MTG cluster node. rsarmy's node container is `{TARGET}`."
    return None


CHECKS = {"minikube": check_minikube, "kubectl": check_kubectl, "docker": check_docker}


def analyse(cmd: str):
    cmd = strip_heredocs(cmd)
    pieces = [cmd] + re.findall(r"\$\(([^()]*)\)", cmd) + re.findall(r"`([^`]*)`", cmd)
    for piece in pieces:
        for seg in segments(tokenize(piece)):
            word, args = command_word(seg)
            if word in CHECKS:
                reason = CHECKS[word](args)
                if reason:
                    return reason
    return None


def main():
    try:
        data = json.load(sys.stdin)
    except Exception:
        return 0
    if data.get("tool_name") != "Bash":
        return 0
    cmd = (data.get("tool_input") or {}).get("command") or ""
    reason = analyse(cmd)
    if reason:
        print(f"[guard-cluster] BLOCKED: {reason}\n(See docs/DEVELOPMENT.md \"Cluster safety\"; hook: .claude/hooks/guard-cluster.py)", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
