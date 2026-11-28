# The board poster's image (infra/k8s/ops/cronjobs.yaml, board-poster): the ops image plus the Claude Code CLI, which
# board.py / architect.py run headless (`claude -p`, Haiku, no tools). Built by `scripts/ops.sh image llm` from the
# host's installed binary (context: claude). Auth: CLAUDE_CODE_OAUTH_TOKEN from the Secret ops-llm (a long-lived token
# from `claude setup-token`, made by the user), never the host's ~/.claude/.credentials.json (it rotates).
ARG OPS=rsarmy/ops:dev
FROM ${OPS}
COPY claude /usr/local/bin/claude
ENV RSARMY_CLAUDE=/usr/local/bin/claude
