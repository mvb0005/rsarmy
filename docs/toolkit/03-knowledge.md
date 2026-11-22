# Slice 3: knowledge

**Goal:** one generated, tested description of where every item comes from and what every station makes, plus the
live and calibrated facts the bots learn. It feeds the planner (slice 4), the recipes (slice 6) and the guides.

## Three layers
| layer | changes | source | lives in |
|---|---|---|---|
| **static**: sources, recipes, stations, banks, coordinates | on a content change | `server/content` via one loader | `bots/data/items.json` (generated, committed) |
| **dynamics**: respawn, restock, spot movement, stock base | on a content change | the same loader | `items.json` |
| **live**: stock-outs, unreachable locs, bad tiles/npcs, bot banks, desk stock, measured cycles | seconds to hours | bots, at run time | `Shared.known` (+ `.tui/known-*.json` on the state volume) |

## Static and dynamics: what the generator extracts
One loader, **`bots/tools/content.py`** (a module, not a script). `gen-guides.py` and `gen-fleet-sites.py` both
import it and drop their private parsers; `gen-items.py` is the third consumer. Facts below were checked in content
on 2026-11-21 unless marked *(verify)*.

| kind | content source | fields |
|---|---|---|
| tree | `skill_woodcutting/configs/trees.dbtable` (levelrequired, tree, productexp, product, respawnrate, successchance) + map loc spawns | obj, level, xp, respawn ticks, success curve, every (level, x, z) |
| rock | `skill_mining/configs/mine.dbtable` *(verify columns)* + map locs | as trees |
| fishing spot | `skill_fishing/configs/fishing.npc` (`fishing_movement_enum` param) + `fishing_movement.enum` + `fishing.param`/`fishing.struct` for catches | npc type, tool, bait, catches by level, every tile, move period 280–530 ticks (`fishing_movement.rs2`) |
| pickpocket / stall | `skill_thieving/configs/pickpocking/pickpocket.dbtable`, `stalls/stealing.dbtable` | npc or loc, level, loot table, stun |
| shop | npc `param=owned_shop,<inv>` (`shop.rs2 ~openshop_activenpc`), `*.inv` stock lines + `restock=yes` + `stockrate`/`stockcount` (Engine-TS `World.ts` ~L1183) | npc, inv, obj, base stock, price, restock ticks per item |
| ground spawn | map files `maps/m*_*.jm2` `==== OBJ ====` (`level x z: obj count`, local coords) | obj, (level, x, z), count, respawn *(verify the obj respawn rule in engine)* |
| npc drop | `drop tables/configs/drop_table.dbtable` | guaranteed drops only, as sources. Random tables are tagged `chance` and costed as expectation *(verify the shape)* |
| recipe | smithing.dbtable (bar, bar_amount, product, levelrequired), fletching.dbtable, cooking_generic.dbtable, runecraft.dbtable, crafting gem/leather dbtables, `smelting/smelting.rs2` *(no dbtable: parse the script's table or hand-list 8 bars, verify)* | inputs, output, level, xp, station kind, ticks per item, make-menu component ids |
| station | map loc spawns by loc category (`cooking_oven`, `cooking_fire`; furnace, anvil and spinning wheel by name *(verify categories)*) | kind, (level, x, z), approach tile (webwalk graph) |
| bank | bank booth locs + banker npcs from maps | (level, x, z), booth loc id |
| reachability | the webwalk graph | each coordinate tagged with whether it's reachable from the spawn and its risk (the tree tiers already do this for trees) |

**Coordinates are always `(level, x, z)`.** `claims::Key` becomes `(u16 id, u8 level, i32 x, i32 z)`. The floor bug
is why.

## Live layer: `swarm::known` (in `Shared`, snapshotted)
`known.rs` today holds untransmitted varps (`.tui/known-varps.json`). It grows into the live layer, and these module
statics move into it:

| today (static) | file | becomes |
|---|---|---|
| `SHORT` | courier.rs | `known.stockout(shop, obj) → until` |
| `TOOL_OUT`, `NURMOF_OUT` | fleet.rs | `known.stockout` |
| `SHOP_OUT` | quest/mod.rs | `known.stockout` |
| `ZAFF_TRIED` | courier.rs | `known.stockout` |
| `BAD_TAKES` | fleet.rs | `known.bad_tile(obj, (l, x, z)) → until` |
| `BAD_NPCS` | fleet.rs | `known.bad_npc(nid) → until` |
| `UNREACHABLE` | fleet.rs | `known.unreachable(site/loc)` (merge with `claims` refusals) |
| claims' refused/unreach | claims.rs | stay in claims (per-resource occupancy is claims' job) and are read by planner through `known` |
| bot banks | `World.bank` (per session, only once seen) | `known.bank(name) → (counts, seen_at)`, persisted, so a plan can say "you have 3 pickaxes in Draynor bank" |
| desk stock | `Shared.desks` / fleet stock | read through `known.desk_stock(desk, obj)` |
| measured cycles | (new, slice 2 CYCLE) | `known.cycle(source) → ticks/item, n, updated`; persisted `.tui/known-cycles.json` |

Every entry has an expiry, so a stale fact fades instead of misleading forever. Persisted entries survive reloads
and restarts.

## Rust side
```rust
// swarm::items (static + dynamics, loaded once like webwalk's graph)
pub struct Items { pub sources: HashMap<u16, Vec<Source>>, pub recipes: Vec<Recipe>, pub stations: Vec<Station>, pub banks: Vec<Bank> }
pub enum SourceKind { Gather { node: NodeRef, tool: Vec<u16>, stat: u8, level: u8 }, Shop { npc: u16, inv: String, price: u32, stock: u32, restock_t: u32 },
                      Ground { at: Tile, respawn_t: u32 }, Drop { npc: u16, chance: f32 }, Pickpocket { npc: u16, stat_lvl: u8 }, Recipe(usize) }
pub struct Source { pub obj: u16, pub kind: SourceKind, pub at: Vec<Tile>, pub per_item_t: u32 /* static estimate */ }
pub type Tile = (u8, i32, i32);
```

## CLI
`items <obj|name>` lists every source with its requirements, location, static per-item ticks and the calibrated
cycle (if any), and the stations and recipes that use it. It's the knowledge equivalent of `webwalk route`.

## Migration
1. Extract `content.py`. Port `gen-fleet-sites.py` to it and prove byte-identical output. Then port `gen-guides.py`
   and prove identical guides.
2. `gen-items.py` → `items.json`, plus golden tests (below).
3. `swarm::items` loader. `fleet-sites.json` stays as the job-site list; it reads tiles from `items.json`.
4. Move the statics into `known`, one PR per file (courier, fleet, supply).
5. Keys get levels: `claims::Key` and `Site.locs` carry `level`.

## Tests
Golden facts, checked against content:
- oak: level 15, its `respawnrate`;
- Rimmington spot: 8 tiles;
- Bob's Axes stock contains bronze pickaxe;
- Zeke's scimitar ladder matches `supply.rs`'s table, after which that table is generated, not hand-written;
- Gerrant's nets.

Plus: the generator is deterministic (two runs, same bytes), and the `known` expiry and persistence round-trip.

## Live acceptance
- `items` answers for every obj any role uses today. Grep the `ids.rs` constants used in planners; none unknown.
- Hot reload and restart: stock-out and unreachable facts survive (today they reset).
- No behaviour change yet. xph.py within noise on all jobs.

## Risks and rollback
- **Content parsing errors** become silent bad plans. Mitigation: the golden tests, plus `items --check`, which
  fails generation when a role's object has no source.
- **Rollback:** the generated file is data, so revert it. The statics' move is per file.

## Open questions (unverified)
- Ground-item respawn: map OBJ spawns respawn on an engine timer *(find in Engine-TS)*.
- Mining rock respawn: `mine.dbtable` columns.
- Smelting has no dbtable. Is the recipe list in `smelting.rs2` stable enough to parse?
- Which drop-table rows are deterministic enough to plan on (imp beads are random: `quest::Do::KillAny`).
