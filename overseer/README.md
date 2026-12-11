# overseer/: watching and steering the army

- `web/`: the army's site (its own pod, `spectate-web`): live spectating, map, bots, incidents, houses, works and the
  Muster Board. See [web/README.md](web/README.md).
- `agent/`: an always-on overseer agent that runs on the host, outside the cluster: headless runs on a timer, with an
  inbox, memory and an allow-list of actions (`scripts/overseer.sh`). See [agent/README.md](agent/README.md).
  The repair loop itself is the triage skill (`.claude/skills/triage`).

Not built: the MCP bridge for driving the webclient described in [docs/OVERSEER.md](../docs/OVERSEER.md) (phase 4 in
`docs/ROADMAP.md`).
