# Prior art: in-engine BotPlayer (Nov 2025, rev 225)

These files come from the user's earlier checkout at `~/osrs/Server/engine` (upstream Engine-TS, base SHA in
`BASE_SHA`, branch 225). That checkout is left untouched.

- `BotPlayer.ts`: an untracked file. A `Player` subclass that finds the nearest rat within 15 tiles and attacks it.
- `engine-225-botplayer.diff`: the tracked changes:
  - `World.ts`: adds `processBots()` to the tick, right after `processNpcs()`.
  - `Player.ts`: adds a no-op `processBot()`. It also replaces `isClientConnected(this)` in `write()` with
    `(this as any).client`. **That's a hack. Don't carry it forward.** Instead, give bots a proper
    null/no-op client (the engine had `src/server/NullClientSocket.ts`) or an explicit `isBot` path.
  - `ClientCheatHandler.ts`: adds a dev command `::bot N` that spawns N bots at Lumbridge (3222,3222).

**It won't apply cleanly to the 274 branch.** The config moved from `Environment.NODE_*` to
`Environment.node.*` / `WorldConfig`, and the files have changed. Re-implement it; don't patch.
It's useful as the Tier-A (in-engine agent) starting point for the phase-1 load benchmark.
