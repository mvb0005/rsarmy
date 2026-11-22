# Slice 1: `task::gather` (live since 2026-11-21)

Template used by every slice doc: **Scope · Types · Data · Migration · Tests · Live acceptance · Risks/rollback ·
Open questions.**

## Scope (done)
- **Deleted from `fleet.rs`:** `gather_op`, `failed_loc`, `resource_loc`, the Woodcutter/Digger/Fisher plan tail, the
  `Rot` home fields, and the home-rock and refusal handling in `think`. `FleetState`'s unreachable marks moved into
  `claims.rs`.
- **Added:** `task/gather.rs` (`step`, `on_fail`, `on_refused`, `on_done`), `task/yields.rs`, the typed
  `exec::Fail { why, kind, action }`, `bots/tools/xph.py`, and `spots` in `fleet-sites.json`.

## Types
```rust
pub enum Source { Locs { locs: Vec<Key>, per: usize, home: Option<Home> }, Spot { ntype: u16, at: Vec<(i32, i32)> } }
pub enum Full { Drop { keep: Vec<u16>, process: Option<Action> }, Caller }
pub struct Gather { pub task: &'static str, pub source: Source, pub full: Full }
pub fn step(g: &Gather, who: &str, w: &World, st: &mut State, claims: &mut Claims) -> Vec<Action>;
pub fn on_fail(who: &str, f: &Fail, st: &mut State) -> Option<String>;
pub fn on_refused(who: &str, loc: Key, st: &mut State, claims: &mut Claims) -> (bool, Option<String>);
pub fn on_done(w: &World, st: &mut State);
```

## Left over (picked up by later slices)
| item | slice |
|---|---|
| The RC miners (`army::mine_plan`) are still bespoke. They move once step ids exist, in their own deploy (they feed Runelord). | 2 |
| YIELD measures op time; cycle time is not measured. | 2 |
| The YIELD fish undercount: the fish desk hand-off and think's food drop replace the op before its Done. | 2 |
| `claims::Key` has no level. | 3 |
| Fetch legs still in the arm: fares, retool, knives, pickaxes, hub iron, iron banking. | 4 |
| The fish desk and the iron hub. | 5, 6 |
| `Full::Process` takes a ready-made `Action` (fletching), not a recipe. | 6 |

## Live numbers
See the ADR "Toolkit slice 1 shipped" in `docs/DECISIONS.md` (xph.py medians, the two bugs it fixed).
