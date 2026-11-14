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

## Verified facts (2026-11-14, engine 5522cd0c; implemented in `bots/crates/rs-proto`)
- **Tables are generated, not hand-copied:** `scripts/gen-protocol.sh` imports ServerGameProt/ServerGameZoneProt/
  ClientGameProt and writes `rs-proto/src/prot.rs` (69 server, 82 client packets). All 69 server sizes match the
  webclient's `ServerProtSizes`. Re-run after every upstream merge.
- **Login:** C→S `[14, x]`; S→C 8 zero bytes, status `0`, then an 8-byte seed. C→S `[16, len, 0xff, p2(274), lowmem,
  9×p4 crc, rsa_len, rsa]`. Revision 274 > 255, hence the `0xff` escape. Success = exactly `[2, min(staff,2), 1]`.
- **CRCs are required:** the server checks the CRC of the 9 archive CRCs. Fetch them from `GET /crc0` on the web port
  (40 bytes: 9×4 CRCs + hash; send the first 36). Bare `/crc` may not match the `/crc:cachebust` route.
- **RSA key: `public.pem` stores n and e SWAPPED.** The real pair is in `private.pem` (512-bit n, 256-bit e), which is
  also what the webclient bundle bakes in. `scripts/gen-fixtures.sh` writes it to `bots/keys/login-rsa.json`.
  Encrypt like the webclient: magnitude bytes, plus a leading 0 if the top bit is set (the server uses jsbn's signed parse).
- **ISAAC:** client encrypts with `Isaac(seed)` and decrypts with `Isaac(seed+50)`. Only the opcode byte is encrypted;
  length prefixes are plain. The engine's JS Isaac is bit-identical to wrapping-u32 ISAAC (golden test: 4 seeds × 1024).
- **Staying online:** TCP sockets idle for 30 s are dropped (`TcpServer` setTimeout). Send `NO_TIMEOUT` (op 120, len 0)
  every few seconds. There's no server AFK kick unless the client sends `IDLE_TIMER`.
- **Spawn:** new accounts start on Tutorial Island (~3094,3106). `@start_tutorial` only runs while `%tutorial < 1000`
  *and* the player is on the island, so one `::tele` off frees the account. On non-production worlds every login is staff 4 (`LoginThread.ts`: `if (!production) staffmodlevel = 4`), so all cheats work and the DB column is ignored.
- **Local position:** PLAYER_INFO starts in bit mode with the local player: `[1][2-bit type]`; type 3 (tele) =
  `level:2, x:7, z:7` relative to `((zone-6)*8)` from REBUILD_NORMAL (p2 zoneX, p2 zoneZ); type 1/2 = 3-bit walk/run
  dirs (CoordGrid.Direction: NW,N,NE,W,E,SW,S,SE; north = +z). Everything after is skipped via the packet length.
- **Movement:** MOVE_GAMECLICK body `ctrl:u8, x:u16, z:u16` (+ `i8,i8` waypoint offsets). With routefinder off the server
  paths to the last point (verified: 7-tile walk in Lumbridge).
- **Locs:** OPLOC1 body `x:u16, z:u16, loc:u16`. Static locs (trees) come from the map files, e.g.
  `content/maps/m50_50.jm2` `==== LOC ====` lines `level lx lz: id shape angle`. Normal tree = loc 1276.

## Gotchas to verify early
- The revision number sent at login must equal the engine's `engine.revision` (`ENGINE_REVISION`).
- Whether the server requires the client's CRC table, cache checksums, or `on_demand` steps before login.
- Whether the server sends anything the client must ACK (e.g. map load done) before the player becomes active.
- Mouse/camera/focus "anti-bot" event packets (`EventMouseClick`, `EventCameraPosition`,
  `EventAppletFocus`, `IdleTimer`) aren't needed on our server. Leave them unsent unless the engine kicks idle players.
