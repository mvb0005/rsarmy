# Random events, roles, fleet-wide event ownership, names and the family tree

Moved verbatim from SKILL.md. Read when touching events, roles or naming.

## Random events (all of rev 274's that can reach us; content dir "macro events" under server/content/scripts)
| Event | Handling |
|---|---|
| Old Man gift / Genie / Drunken dwarf | talk when it says our name; gift junk (kebab, spinach roll, casket, beer) dropped; genie lamp rubbed → Runecraft (Runelord) / Mining |
| Strange box, mime, maze | `cube_tick`, `mime_tick`, maze routes |
| Strange plant (triffid) | pick the fruit (only its target can: "It's not here for you" → ignore it); fruit dropped |
| Swarm, angry triffid, rock golem | flee when it targets us (portal out of the mine/altar) |
| Lost pickaxe | handle off, head picked up (≤12 tiles), head used on handle, re-wield |
Not reachable for us: fishing, woodcutting, thieving, prayer events, and mining gas (not on rune essence).
**Teleported anyway** (a failed Old Man / Genie, or a blocked maze/mime return): `recovery.rs` takes over. It goes
down floor by floor, walks a `rec_*` route to the tower, and takes the 30-coin boat off Karamja. Log lines are
`RECOVER start/ok/HELP`. All 37 spots are precomputed and tested with `bin/rectest` on a local engine: docs/RECOVERY.md.
If a new spot or landing fails, regenerate with `scripts/gen-routes.sh` (it exits non-zero if any spot has no way back).

## Roles
- **Crafter** (Runelord): lives on the altar's approach tile; crafts; answers each trade request once.
- **Runner**: quest → mine → walk → enter the ruins → trade the crafter.
- **Hauler** (runner without a talisman after the quest): mine → walk → stand on (2984,3288) → trade the Ferry.
- **Ferry** (auto-appointed talisman holder once ≥ 2 haulers exist): waits on (2983,3288), takes a hauler's 27,
  goes in, trades the crafter, exits. One ferry handled 13 loads in 8 min with 12 haulers queued (2026-11-14).

## Fleet-wide event ownership (2026-11-15)
Every random event belongs to one player, so `army::events_observe` keeps a shared registry (`Shared.rand_events`, nid →
owner; `rand_events` in the status json). Every bot reports the event npcs it sees each think. The owner is pinned by
whoever can tell first: the npc faces a player's slot (swarm/golem/triffid/genie), calls a bot's name (longest match:
"Ora Jet" contains "Jet"), or the owner claims it (talked / picked the fruit). `EventCtl::interrupt` never flees from or
picks another bot's event. Strange plants have no face or name, so they're tried one bot at a time, closest first and the
crafter last. A "not here for you" answer marks that bot fleet-wide, and after 20 s anyone may try. Log: `event owner: …`.
Before this, 108 bots fled one swarm, and 13 bots queued to pick one plant.

## Names and the family tree
Founders are the mineral names (`BASE_NAMES`). Every later bot is a founder's child, "<Given> <Founder>" (≤ 12 chars,
`family_names()` in army.rs). `scripts/rcarmy-family.py [Founder]` prints the tree with jobs. Renaming a live account goes through
the in-army queue (`plan_renames`/`rename_step`: park → logout → `scripts/rcarmy-rename.sh old new` renames `account.username`
plus the login server's `data/players/main/<safe>.sav` → relog). One bot at a time, ~15 s each, never the crafter. Everything
else in the DB is keyed by account id. The 62 GeodeNNN accounts were renamed this way (2026-11-15).
