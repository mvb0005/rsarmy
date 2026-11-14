---
name: mbp-access-test
description: Verify the user's MacBook Pro can reach something on this WSL host over Tailscale (webclient, game port, overseer, a new port), by testing first with a throwaway container and then asking the user to run exact commands on the MBP. Use it whenever a new port or service must be reachable from the MBP, before deciding how to expose something (since minikube --ports is fixed at creation), when the user reports "can't connect from my mac", or to close out an exit criterion that says "from the MBP". WSL-side checks alone don't count.
---

# MBP access test

Path: MBP → Tailscale → `mvb-desktop` (MagicDNS; = 100.123.76.47, full `mvb-desktop.tail3aaeff.ts.net`) →
WSL (networkingMode=mirrored) → docker-published port → minikube NodePort.

A curl from WSL to 100.123.76.47 proves nothing about inbound traffic: it never crosses the Windows/Hyper-V
firewall. Only a request from the MBP does.

## 1. Cheapest proof first (before changing the cluster)
Publish a throwaway server on the exact IP and mechanism you plan to use:
```bash
docker run -d --rm --name rsarmy-bindtest -p 100.123.76.47:18888:8080 node:24-slim \
  node -e 'require("http").createServer((q,s)=>s.end("ok\n")).listen(8080)'
```
Docker binds IPs, not names, so bind to 100.123.76.47 and give the user `mvb-desktop` URLs.

## 2. Ask the user (AskUserQuestion), with exact commands and what each result means
Put the commands in the question so it stands alone:
```
curl -m5 http://mvb-desktop:18888/                                           # throwaway container → "ok"
curl -m5 -o /dev/null -w '%{http_code}\n' http://mvb-desktop:8888/rs2.cgi    # real service → 200
nc -z -w5 mvb-desktop 43594 && echo game-ok                                  # game TCP
```
Or `scripts/check-access.sh` if they have the repo on the MBP (its default host is `mvb-desktop`).

| Result | Meaning | Next |
|---|---|---|
| All OK | Docker-published ports work over Tailscale | proceed (`--ports` with `127.0.0.1:` + `100.123.76.47:` prefixes) |
| Plain process OK, docker port fails | Docker publish isn't reachable in mirrored mode | host-side forward or `kubectl port-forward --address 100.123.76.47` |
| Nothing OK | Almost certainly the Windows/Hyper-V firewall | **propose** a specific rule and let the user apply it: it's outward-facing, so never change Windows firewall settings yourself |
| Name fails, IP works | MagicDNS off on the MBP | use the IP, or ask the user to enable MagicDNS |

## 3. Clean up and record
`docker rm -f rsarmy-bindtest`. If the result decided an exposure method, append an ADR (`/checkpoint`).
Recorded so far: 2026-11-14, docker publish on 100.123.76.47 is reachable from the MBP with no firewall change.

Never expose the engine management port 8898 (its `/setup` rewrites config), or the minikube API server and SSH, beyond loopback.
