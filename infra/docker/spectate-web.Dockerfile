# rsarmy spectate dashboard (overseer/web): its own pod, so dashboard/map changes never restart world-0.
# Build context: repo root (see scripts/spectate-web.sh). Same base as the engine image, so nothing new is pulled.
#   docker build -f infra/docker/spectate-web.Dockerfile -t rsarmy/spectate-web:dev .
FROM node:24-slim
WORKDIR /app
COPY overseer/web/server.mjs ./
COPY overseer/web/public/index.html overseer/web/public/map.html ./public/
# build artifacts: the webclient's world-map bundle (bun run build) and the engine's packed world map
COPY server/webclient/out/mapview.js ./public/mapview.js
COPY server/engine/data/pack/mapview/worldmap.jag ./public/worldmap.jag
USER node
EXPOSE 8899
CMD ["node", "server.mjs"]
