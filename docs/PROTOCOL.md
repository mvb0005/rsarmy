# Rev-274 protocol: where to look, what to build

Source of truth is the engine (`server/engine`, branch 274). The webclient (`server/webclient`) is the
reference *client-side* implementation of the same protocol. Port from these files; don't guess.
Paths were verified 2026-11-14.

## Files
| Concern | Server side (engine) | Client side (webclient) |
|---|---|---|
| Login handshake, seed, RSA block, ISAAC seeding, revision check | `src/engine/World.ts` (search `rsadec`, `new Isaac`) | search `rsaenc` / `Isaac` in `src/client/` |
| ISAAC cipher | `src/io/Isaac.ts` | `src/io/Isaac.ts` |
| Byte/bit buffers, RSA enc/dec | `src/io/Packet.ts` | `src/io/Packet.ts` |
| RSA keys | `data/config/private.pem`, `public.pem` | `webclient/rsa.ts` (injects public key at bundle time) |
| Client → server packets | opcodes+sizes: `src/network/game/client/ClientGameProt.ts` / `ClientGameProtRepository.ts`; decoders `src/network/game/client/codec/*Decoder.ts`, handlers in `src/network/game/client/handler/` | client's packet writers |
| Server → client packets | opcodes: `src/network/game/server/ServerGameProt.ts` (+ `ServerGameZoneProt.ts`); encoders `src/network/game/server/codec/*Encoder.ts` | client's packet readers |
| Player info (bit-packed, masks) | `server/codec/PlayerInfoEncoder.ts` (info building referenced from `World.ts`, `NetworkPlayer.ts`) | `getPlayerPos/…` in client |
| NPC info | `codec/NpcInfoEncoder.ts` | |
| Map region / rebuild | `codec/RebuildNormalEncoder.ts` | |
| Zone updates (objs, locs) | `UpdateZone*Encoder.ts`, `ObjAdd/Del`, `LocAddChange/Del` | |
| Movement | `client/codec/MoveClickDecoder.ts`, `handler/MoveClickHandler.ts` | |

## Minimum viable headless bot (phase 2 exit)
1. TCP connect to `:43594`, read the server seed, build the login block (RSA-encrypt ISAAC seeds +
   uid/username/password), and set up encryptor and decryptor ISAAC (decryptor seed + 50 per engine).
2. Read frames: ISAAC-decrypted opcode, then a fixed / var-byte / var-short length from the size table.
   **Unknown or unsized opcodes desync everything**, so the size table must be exact.
3. Handle REBUILD_NORMAL (know your region), PLAYER_INFO (at least the local player's movement, while
   parsing other players and masks enough to skip them), UPDATE_STAT, UPDATE_INV_*, MESSAGE_GAME.
4. Send MOVE_GAMECLICK with a destination (`NODE_CLIENT_ROUTEFINDER=false`), OPNPC/OPLOC/OPOBJ, and
   IF_BUTTON. Reply to whatever keepalive/idle mechanism the engine expects (check `IdleTimer`,
   `NODE_SOCKET_TIMEOUT`, and the socket timeout logic).
5. A golden test: record a real webclient session's decrypted packets (add a debug tap in the engine,
   gated behind config) and replay them against `rs-proto` decoders.

## Gotchas to verify early
- The revision number sent at login must equal the engine's `engine.revision` (`ENGINE_REVISION`).
- Whether the server requires the client's CRC table, cache checksums, or `on_demand` steps before login.
- Whether the server sends anything the client must ACK (e.g. map load done) before the player becomes active.
- Mouse/camera/focus "anti-bot" event packets (`EventMouseClick`, `EventCameraPosition`,
  `EventAppletFocus`, `IdleTimer`) aren't needed on our server. Leave them unsent unless the engine kicks idle players.
