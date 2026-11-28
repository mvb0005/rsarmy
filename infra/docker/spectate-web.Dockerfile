# rsarmy spectate dashboard (overseer/web): its own pod, so dashboard/map changes never restart world-0.
# Build context: repo root (see scripts/spectate-web.sh). Same base as the engine image, so nothing new is pulled.
#   docker build -f infra/docker/spectate-web.Dockerfile -t rsarmy/spectate-web:dev .
FROM node:24-slim
WORKDIR /app
COPY overseer/web/server.mjs overseer/web/board.mjs overseer/web/kube.mjs overseer/web/media.mjs overseer/web/keys.mjs overseer/web/history.mjs overseer/web/players.mjs ./
# every page (*.html) and the site shell (public/site/): the .dockerignore whitelist keeps local build copies out
COPY overseer/web/public/ ./public/
# build artifacts: the webclient's world-map bundle (bun run build) and the engine's packed world map
COPY server/webclient/out/mapview.js ./public/mapview.js
# the game panes' client (pane.html imports ./client/client.js; it loads ondemandworker.js and the midi wasm beside it)
COPY server/webclient/out/client.js server/webclient/out/ondemandworker.js server/webclient/out/tinymidipcm.wasm ./public/client/
COPY server/engine/data/pack/mapview/worldmap.jag ./public/worldmap.jag
USER node
EXPOSE 8899
CMD ["node", "server.mjs"]
