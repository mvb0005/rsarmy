# overseer/: bridge + MCP server

Not created yet; phase 4 in `docs/ROADMAP.md`. Full design: `docs/OVERSEER.md`.

- `mcp/`: MCP server (stdio) that Claude Code loads via the workspace `.mcp.json`. Tools: `world_status`,
  `list_bots`, `bot_assign`, `server_cmd`, `client_screenshot`, `client_click`, `client_command`, `client_state`.
- The engine-side bridge lives in the engine's `rsarmy` branch (`server/engine/src/...`). The
  webclient hook lives in the webclient's `rsarmy` branch.
