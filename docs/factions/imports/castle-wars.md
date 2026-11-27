# Castle Wars: assets wanted from the later cache (rev 377)

Feature owner: castle-wars (2026-11-27). Everything below runs on a stand-in today; each line says which.
Names are the later cache's debug names where we know them, else a description; ids are to be confirmed against
the rev-377 cache by the importer (`bots/tools/cache_import.py`, docs/factions/CACHE-IMPORT.md).

## Map squares (the underground; section 2 of the spec: missing in 274)
| square | what | stand-in today |
|---|---|---|
| m37_148 (x 2368–2431, y 9472–9535) | the tunnels under the battlefield, the collapsible walls and rockslides, the Zamorak waiting room | lobby waiting; the cellar ladders, middle trapdoors and thin stairs answer "blocked" |
| m38_148 (x 2432–2495, y 9472–9535) | the Saradomin waiting room and its exits | lobby waiting |
| m36_148 | the western edge of the tunnels, if the import shows it is used | none |
Placed locs that must come with them: `castlewars_blocked_tunnel_*` (Mine), `castlewars_cavewall_rockslide`
(Collapse), `castlewars_*_exit` (the waiting-room exits). Their 274 loc configs exist; only placements are missing.
Regenerate webwalk after the import (`scripts/gen-webwalk.sh`).

## Objs (inventory and worn models; 274 has none)
| obj | stand-in today |
|---|---|
| Saradomin standard, Zamorak standard (wielded, two-handed) | steel 2h sword model recoloured blue / red |
| Saradomin cloak, Zamorak cloak (cape slot) | `saradomin_cape` / `zamorak_cape` models |
| Saradomin hood, Zamorak hood (head slot) | wizard hat recoloured |
| Bandages | `bandage`-like cloth: `chef_hat` inv model? (we use the plain `rope` model recoloured white) |
| Barricade (item) | `plank` model |
| Explosive potion | `vial_water` model recoloured |
| Castle wars ticket | `rope`/paper model (we use the `scroll` model) |
| Castle wars manual | `book` model |
| Red, white, gold decorative armour (helm, platebody, platelegs, kiteshield, longsword) | steel / mithril / adamant models recoloured |

## NPCs
| npc | stand-in today |
|---|---|
| Lanthus | a human model (`man` body parts) |
| Barricade ×4 (Saradomin, Saradomin burning, Zamorak, Zamorak burning; OSRS npc 5722–5725) | the 274 `castlewars_barricade` / `_burning` loc models as npc models |
| Rabbit (transform for a Saradomin-side player wearing Zamorak items) | not built (the transforms are last in the order) |

## Interfaces and sprites
| interface | stand-in today |
|---|---|
| The Castle Wars score overlay (flag icons, scores, time) | a text-only overlay of our own (`castlewars_overlay.if`) |
| The catapult aiming interface (X/Y arrows, Fire) | two number prompts (`p_countdialog`) |
| The scoreboard interface | a text interface of our own |

## Seqs / spotanims
- Catapult fire anim and the rock projectile spotanim: stand-in, the 274 cannonball projectile.
- Barricade burning: stand-in, the `fire` loc anim.
