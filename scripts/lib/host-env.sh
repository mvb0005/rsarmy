# Sourced by scripts that publish or print host addresses (up.sh, spectate-web.sh).
# Machine-specific values live in scripts/local.env (gitignored), e.g.
#   TS_IP=100.x.y.z        # this host's Tailscale IP (docker binds IPs, not names)
#   TS_NAME=myhost         # its Tailscale MagicDNS name, for URLs
# Without it: TS_IP = the first Tailscale (100.64.0.0/10) address on an interface, TS_NAME = this host's name.
_here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck disable=SC1091
[[ -f "$_here/local.env" ]] && source "$_here/local.env"
if [[ -z "${TS_IP:-}" ]]; then
    TS_IP=$(ip -4 -o addr show 2>/dev/null | grep -oE 'inet 100\.(6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7])\.[0-9]+\.[0-9]+' \
        | head -1 | cut -d' ' -f2 || true)
fi
TS_NAME="${TS_NAME:-$(hostname | tr '[:upper:]' '[:lower:]')}"
