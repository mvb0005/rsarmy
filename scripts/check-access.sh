#!/usr/bin/env bash
# Run from the MBP (or the desktop) to verify the server is reachable over Tailscale.
# Usage: scripts/check-access.sh [host] [web_port] [game_port]
# Default host: Tailscale MagicDNS name (= 100.123.76.47; full name mvb-desktop.tail3aaeff.ts.net)
HOST="${1:-mvb-desktop}"; WEB="${2:-8888}"; GAME="${3:-43594}"
ok=0
if curl -fsS -o /dev/null -m 5 "http://$HOST:$WEB/rs2.cgi"; then echo "web  OK  http://$HOST:$WEB/rs2.cgi"; else echo "web  FAIL http://$HOST:$WEB/rs2.cgi"; ok=1; fi
if nc -z -w 5 "$HOST" "$GAME" 2>/dev/null; then echo "game OK  $HOST:$GAME"; else echo "game FAIL $HOST:$GAME"; ok=1; fi
[ $ok = 0 ] || echo "If failing: is the engine running and bound to 0.0.0.0? Windows Firewall inbound rule for these ports? WSL networkingMode=mirrored?"
exit $ok
