#!/usr/bin/env bash
# Clone (or verify) the LostCity upstream repos into server/.
# Usage: scripts/bootstrap.sh            # use rev from pins.lock
#        REV=225 scripts/bootstrap.sh    # different revision branch (fresh clone dirs only)
#        PIN=1 scripts/bootstrap.sh      # also checkout the SHAs in pins.lock (detached HEAD;
#                                        #   only valid with the pinned rev, since clones are single-branch)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
REV="${REV:-$(awk -F= '/^rev=/{print $2}' pins.lock)}"
ORG=https://github.com/LostCityRS

clone() { # repo dir branch
  if [ -d "$2/.git" ]; then echo "exists: $2 ($(git -C "$2" rev-parse --abbrev-ref HEAD))"; return; fi
  git clone --single-branch -b "$3" "$ORG/$1" "$2"
}

[ -d server/.git ] || git clone "$ORG/Server.git" server
clone Engine-TS server/engine "$REV"
clone Content   server/content "$REV"
clone Client-TS server/webclient "$REV"
printf '{ "rev": "%s" }\n' "$REV" > server/server.json

if [ "${PIN:-0}" = 1 ]; then
  while IFS='=' read -r k v; do
    case "$k" in server|engine|content|webclient)
      d=server; [ "$k" = server ] || d="server/$k"
      git -C "$d" checkout -q "$v" && echo "pinned $k -> $v";;
    esac
  done < pins.lock
fi

node -e 'process.exit(+process.versions.node.split(".")[0] >= 24 ? 0 : 1)' \
  || echo "WARNING: engine needs Node >= 24 (have $(node -v)). Run: nvm install 24 && nvm use 24"
