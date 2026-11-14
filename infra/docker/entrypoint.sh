#!/bin/sh
# rsarmy engine entrypoint. Usage: rsarmy-entrypoint [world|login|friend|logger|migrate]
#
# Engine-TS does NOT read process.env at runtime: it reads data/config/world.json, and only if that
# file is missing does it migrate a legacy `.env` (same variable names: NODE_ID, LOGIN_HOST, DB_HOST, ...;
# see migrateFromLegacyEnv in src/util/WorldConfig.ts) into world.json. We reuse that upstream mapping:
# dump the relevant container env into .env and let the engine generate world.json on first load.
# Pods must set enableServiceLinks: false, or k8s injects LOGIN_PORT=tcp://... style vars that clobber ours.
set -eu
cd /opt/server/engine

# StatefulSet ordinal -> NODE_ID (world-0 -> 10, world-1 -> 11, ...)
if [ -z "${NODE_ID:-}" ] && [ -n "${POD_NAME:-}" ]; then
    ord="${POD_NAME##*-}"
    case "$ord" in ''|*[!0-9]*) ;; *) NODE_ID=$(( ${NODE_ID_BASE:-10} + ord )); export NODE_ID ;; esac
fi

rm -f data/config/world.json .env
env | grep -E '^(EASY_STARTUP|WEBSITE_REGISTRATION|WEB_|ENGINE_REVISION|NODE_|LOGIN_|FRIEND_|LOGGER_|DB_|KYSELY_VERBOSE|BUILD_)' \
    | grep -v '^NODE_ID_BASE=' > .env || true
TSX=./node_modules/.bin/tsx
$TSX -e "import('#/util/WorldConfig.js').then(m => { const c = m.loadWorldConfig(); console.log('[rsarmy] node', c.node.id, 'login', c.login.host + ':' + c.login.port, 'db', c.db.backend + '@' + c.db.host); })"

role="${1:-world}"
case "$role" in
    world)   exec $TSX src/app.ts ;;
    login)   exec $TSX src/login.ts ;;
    friend)  exec $TSX src/friend.ts ;;
    logger)  exec $TSX src/logger.ts ;;
    migrate) exec $TSX tools/server/prisma-multi.ts migrate deploy ;;
    # Init container: block until the DB answers AND the schema is migrated. Otherwise login's
    # world_startup handler (resets account_login.logged_in for the node) fails silently and
    # accounts stay "already logged in" after a world restart.
    wait-db) exec node -e '
        const mysql = require("mysql2/promise");
        const e = process.env;
        (async () => {
            for (let i = 0; ; i++) {
                try {
                    const c = await mysql.createConnection({ host: e.DB_HOST, port: +(e.DB_PORT || 3306), user: e.DB_USER, password: e.DB_PASS, database: e.DB_NAME });
                    await c.query("SELECT 1 FROM account_login LIMIT 1");
                    await c.end();
                    console.log("[rsarmy] db ready"); process.exit(0);
                } catch (err) {
                    if (i % 5 === 0) console.log("[rsarmy] waiting for db:", err.code || err.message);
                    await new Promise(r => setTimeout(r, 2000));
                }
            }
        })();' ;;
    *)       exec "$@" ;;
esac
