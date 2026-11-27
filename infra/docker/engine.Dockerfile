# rsarmy engine image (LostCity rev 274). Build context: repo root  (see scripts/up.sh)
#   docker build -f infra/docker/engine.Dockerfile -t rsarmy/engine:dev .
# One image runs every role: world (default), login, friend, logger, migrate. See entrypoint.sh.
FROM node:24-slim

# openssl: prisma's migrate engine links against it.
RUN apt-get update \
 && apt-get install -y --no-install-recommends openssl ca-certificates \
 && rm -rf /var/lib/apt/lists/*

WORKDIR /opt/server/engine
COPY server/engine/package.json server/engine/package-lock.json ./
# --ignore-scripts=false: prisma/esbuild postinstalls must run (npm 11 skips un-allowlisted ones).
RUN npm ci --no-audit --no-fund --ignore-scripts=false \
 && npx prisma --version >/dev/null

COPY server/content /opt/server/content
COPY server/engine ./

# Pack the cache at build time (≈15 s) so pods start in seconds. Uses default config: srcDir=../content.
# BUILD_VERIFY=false: our content adds objs (teleport tablets, docs/FACTIONS.md), so the cache no longer matches
# upstream's checksums. A throwaway .env carries it (the engine reads no process.env); the entrypoint rebuilds config.
RUN printf 'BUILD_VERIFY=false\n' > .env \
 && npx tsx tools/pack/Build.ts \
 && rm -f .env data/config/world.json \
 && test -f data/pack/server/script.dat

COPY --chmod=0755 infra/docker/entrypoint.sh /usr/local/bin/rsarmy-entrypoint
EXPOSE 8888 43594 8898 43500 43501 45099
ENTRYPOINT ["rsarmy-entrypoint"]
CMD ["world"]
