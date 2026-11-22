# Slice 6: recipes and pipelines (`task::process`, `Deliver` chains)

**Goal:**
- One task runs every "use inputs at a station, get products" flow: smelt, smith, cook, fletch, spin, craft,
  runecraft. Its data comes from slice 2's recipes.
- The multi-bot pipelines become chains of planner goals over desks and banks: ore → notes → Quartermaster; bars →
  smiths; courier shipments; the iron hub.

## Scope
**Deletes:**
- `fleet::smith_plan`, `smith_ui`, `smith_product`, `iron_product`, `smith_anvil`;
- `iron_plan`, `hauler_plan`, `iron_bank_trip`;
- `fletch_action`/`fletch_pick` (they become a recipe; `Action::Fletch` stays the primitive);
- `cook_book`;
- the cook-on-range parts of the fish desk loop (the trade half moved in slice 5);
- courier shipment planning in `courier.rs` (`report_hub_iron`/`hub_iron_total` move to `known.bank`);
- `gather::Full::Drop.process: Option<Action>`, which becomes `Full::Process(RecipeId)`.

## Types
```rust
pub struct Recipe { pub id: RecipeId, pub inputs: Vec<(u16, u32)>, pub output: (u16, u32), pub stat: u8, pub level: u8,
                    pub xp: u32, pub station: StationKind, pub per_item_t: u32, pub ui: MakeUi }
pub enum MakeUi { UseOnStation, MakeMenu { menu: u16, button: u16, count_prompt: bool }, Smithing { com: u16 } }
pub struct Process { pub recipe: RecipeId, pub station: Option<Tile>, pub until: Until }   // Until::InputsGone | Count(n)

pub fn step(p: &Process, w: &World, st: &mut State) -> Vec<step::Step>;   // walk to station, use/open, answer the make menu, wait out the queue
```
**Hard-won rules it keeps** (from `exec.rs Fletch` and `smith_ui`):
- After the make menu, send nothing while the server's weak queue works through the items. Any click closes the
  modal.
- After 4 s without an input used (a level-up box), use the tool again.
- The anvil and furnace menus are answered at most once per 1.2 s.

## Pipelines as goals
| pipeline today | as goals |
|---|---|
| Gatherer mines → notes at bank → QM (`fleet.rs` Gatherer arm) | `Gather{Full::Caller}` → `Deliver { ore_note, n, Desk(qm) }` (planner: bank note-withdraw, walk, desk) |
| iron Digger banks own ore; hub iron reported; couriers ship (courier.rs, ADR 2026-11-21 "bank to bank") | `Gather{Full::Bank}` + the courier's `Deliver { CERT_IRON, n, Desk(qm) }` with `BankToBank` |
| Ardougne iron smith sitter fed bars (memory: ardy-iron-smith) | sitter: `Process { smith }` at an anvil; feeders: `Deliver { IRON_BAR, n, Bot(sitter) }` |
| bronze Smiths pick up Diggers' dropped ore, smelt at Lumbridge, smith at Varrock west | `Have { COPPER, 13 } + Have { TIN, 13 }` (ground source preferred: Diggers' drops) → `Process(smelt)` → `Process(smith)` |
| woodcutters fletch on full | `Gather { full: Process(fletch_best) }` |
| fishers → cooks | `Gather { full: Deliver(Desk(fish)) }`; cook: desk owner + `Process(cook)` |

## Migration
1. `task::process` with fletching, the smallest (already one Action). Woodcutters move to `Full::Process`.
2. Cooking (the fish desk's cook half).
3. Smelting and smithing (bronze Smiths; the Ardougne iron sitter).
4. Pipelines: the Gatherer→QM chain, then the iron hub and courier shipments, together with the courier's owner if
   another session holds it (`.claude/worktrees/courier`).

## Tests
- Recipe goldens from content: the bronze bar needs 1 copper + 1 tin; a steel scimitar needs N bars at level M; the
  shortbow fletch button.
- `tests/fleet_fletch.rs` and `fleet_cook.rs` pass through `task::process`.
- `process::step` never sends during a running make queue (the harness counts packets).

## Live acceptance
- xph.py per job (Smith, Cook, Woodcutter with fletching) no worse over ≥ 4 min windows. Fletching xp/h appears in
  CYCLE lines.
- QM stock and courier shipment rates no lower (status `fleet.qm`, `pipeline`).

## Risks and rollback
- **Make-menu ids differ per recipe family.** They're generated from content interfaces, with a golden per family.
- **Rollback:** per recipe family.

## Open questions (unverified)
- Smelting data comes from `smelting.rs2`, with no dbtable (slice 2 open question).
- Does the Ardougne sitter's feed rate need a dedicated hauler, or do `Deliver` goals from the hub Diggers suffice?
  Decide from `errand sim`.
