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
(Saradomin, Saradomin burning, Zamorak, Zamorak burning). 5 NPC ids of the shared 688. Second shift: `npc377_1529` sheep, `npc377_1530` rabbit, `npc377_1531` imp (the
god-item transforms; models `mdl377_2887`, `3784`, `3786`, `3787`, `4042`; seqs reused): 8 NPC ids in all.

## Locs (**imported**)
`loc377_4900/4901` (a dropped standard, "Take"), `loc377_4902/4903` (the standard on its stand, "Capture"), plus the
map squares' own (energy barriers, Zamorak's side door `loc377_4467` with our Picklock op added, ladders, a railing
and a barrel). The rest of the `castlewars_*` locs are ours (reused: identical in 377).

## Interfaces (rev 377 is inspect-only: rebuilt by hand from `show interface <id> --json`, second shift)
Generated once from the inspect JSON by a throwaway script (positions, models, fonts, colours and CS1 scripts as
cached; 377 varbits/varps mapped to ours), then committed as source. Our ids **11400-11460** (pinned range 11400-11499).

| ours | rev 377 | what | ids |
|---|---|---|---|
| `castlewars_sara` | 11146 | in-game overlay, Saradomin players (both scores, both flags, minutes; own castle: door health, side door, two tunnel rocks, catapult) | 11400-11423 |
| `castlewars_zam` | 11344 | the same for Zamorak (its side panel reads Zamorak's bits) | 11424-11447 |
| `castlewars_waiting` | 11479 | waiting room: "Time until next game starts: N" / "Waiting for players to join the other team." | 11448-11449 |
| `castlewars_scoreboard` | 11333 | lobby scoreboard "Total Wins This Season!" | 11450-11460 |
| the shop frame (`shop_template`, 274) | 11367 | the ticket exchange: 377's exchange **is** the shop frame (same tiles, borders, 8-wide grid; 3 tiles a few px off, title left-aligned in 377) | none new |

Models imported for the overlay and scoreboard icons: `mdl377_4853`, `4855`, `4858`, `4859`, `4861`, `4862`.

## Hand-pinned ids (not importer-assigned; the orchestrator renumbers at merge)
| kind | ids | names |
|---|---|---|
| varp (pinned range 490-519) | 490-502 (first shift), **503-506** | `cw_hud_sara`, `cw_hud_zam`, `cw_hud_mins` (transmitted: the overlay's CS1 reads them, as 377 read its varps 378/377/380); `cw_transformed` (perm) |
| varbit (no pinned range: will collide with Farming's 71-79) | **71-84** | `cw_sara_*`/`cw_zam_*`: door 0-6, side 7, rocks1 8, rocks2 9, catapult 10, flag 21-22, score 24-31 (377 varbits 136-155) |
| inv (pinned 235-239) | **235** | `castlewars_exchange` |
| interface (pinned 11400-11499) | **11400-11460** | above |
| varn | generated (`pack/varn.pack` is ignored) | `npc_cw_hud1/2` added |
| numeric map spawn line | `m38_48.jm2` | Lanthus at 2440,3088 (first shift) |

## Still stand-ins
| what | stand-in |
|---|---|
| the catapult aiming interface (377 interface 11169) | two number prompts (`p_countdialog`). 377's has **164 components** (mostly the frame: 30 tiles, ~100 borders), which can't fit our 100-id range next to the overlays; it needs its own range of 164 ids (asked) |
