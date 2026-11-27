# Castle Wars: assets from the later cache (rev 377)

Feature owner: castle-wars (2026-11-27). The importer landed the same day; everything below marked **imported** is in
content branch `castle-wars` under `scripts/_import/r377/` and `models/_import/r377/` (names are the tool's
deterministic `obj377_<id>` etc.), with the server-side fields added by hand at the end of each config.

## Map squares
| square | what | status |
|---|---|---|
| 37,48 | the arena surface, rev 377's version: Energy Barriers (`loc377_4469/4470`) on the spawn rooms, the bandage tables moved into the spawn rooms (18 Apr 2005), the 377 ladders (`loc377_4911/4912/6280/6281`), the side doors one tile over | **imported** (`import map 37 48 --force`). The two static standards (`loc377_4902/4903`) are taken out of the `.jm2`: our controller places them when a game starts (ours) |
| 37,148 | the tunnels, rocks, cave walls and both waiting rooms (Saradomin south-west, Zamorak north-east, exit portals 4389/4390) | **imported** |
| 38,148, 36,148 | the cave edges around them | **imported** |
| 38,48 (lobby) | ours (274) plus one NPC spawn line (Lanthus at 2440,3088) | unchanged |
Webwalk regenerated after the import (`scripts/gen-webwalk.sh`, gen 15). The arena's inside isn't in the graph:
the team-only doors and barriers are "special" handlers, so the bots' Brain walks the arena itself.

## Objs (all **imported**)
| ours (before) | rev 377 | name |
|---|---|---|
| standards | `obj377_4037`, `obj377_4039` | Saradomin / Zamorak banner ("The Saradomin Team Standard"), wielded two-handed |
| team cloak + hood | `obj377_4041`, `obj377_4042` | Hooded cloak (team 1/2; the `team` opcode is dropped: the 274 client can't decode it) |
| rock | `obj377_4043` | Rock ("I can use this with the catapult") |
| explosive potion, climbing rope, bandages, toolbox, barricade, manual, ticket | `obj377_4045/4047/4049/4051/4053/4055/4067` | |
| red decorative armour | `obj377_4068`–`4072` | sword, platebody, platelegs, helm, shield (steel stats) |
| white, gold decorative armour | `obj377_4503`–`4507`, `obj377_4508`–`4512` | mithril, adamant stats |
| reward hoods and cloaks | `obj377_4513`–`4516` | Castlewars hood / cloak, both teams |

## NPCs (all **imported**)
`npc377_1526` Lanthus (also the game's controller: varns, 5-tick timer), `npc377_1532`–`1535` the four barricades
(Saradomin, Saradomin burning, Zamorak, Zamorak burning). 5 NPC ids of the shared 688.

## Locs (**imported**)
`loc377_4900/4901` (a dropped standard, "Take"), `loc377_4902/4903` (the standard on its stand, "Capture"), plus the
map squares' own (energy barriers, Zamorak's side door `loc377_4467` with our Picklock op added, ladders, a railing
and a barrel). The rest of the `castlewars_*` locs are ours (reused: identical in 377).

## Still stand-ins
| what | stand-in |
|---|---|
| the score overlay (flag icons, scores, time) | our text overlay `castlewars_overlay` (interface ids 11400–11407) |
| the catapult aiming interface | two number prompts (`p_countdialog`) |
| the scoreboard interface | a message box |
| the ticket exchange interface | Lanthus's dialogue menus |
| the god-item transforms (sheep, imp, rabbit: npc 1529–1531) | not built (last in the order) |
