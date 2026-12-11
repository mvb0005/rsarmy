#!/usr/bin/env bash
# Run from the MBP (or the desktop) to verify the server is reachable over Tailscale.
# Usage: scripts/check-access.sh [host] [web_port] [game_port]
# Host: the desktop's Tailscale MagicDNS name or IP (arg 1, else RSARMY_HOST, else localhost)
HOST="${1:-${RSARMY_HOST:-localhost}}"; WEB="${2:-8888}"; GAME="${3:-43594}"
ok=0
if curl -fsS -o /dev/null -m 5 "http://$HOST:$WEB/rs2.cgi"; then echo "web  OK  http://$HOST:$WEB/rs2.cgi"; else echo "web  FAIL http://$HOST:$WEB/rs2.cgi"; ok=1; fi
if nc -z -w 5 "$HOST" "$GAME" 2>/dev/null; then echo "game OK  $HOST:$GAME"; else echo "game FAIL $HOST:$GAME"; ok=1; fi
[ $ok = 0 ] || echo "If failing: is the engine running and bound to 0.0.0.0? Windows Firewall inbound rule for these ports? WSL networkingMode=mirrored?"
exit $ok
