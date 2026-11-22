# Slice 8: quests on the planner

**Goal:** a quest spec states its stages and its quest-specific interactions. Every *fetch* (an item to hold, a
place to be, a level to reach) is a planner goal, not a hand-written `Do` with hard-coded spawn tiles. This slice
proposes the interface. **The session that owns the quester adopts it** (memory: another session works on the
quester).

## Today
`quest/mod.rs` (~1.5k lines) defines `Do` (~25 variants, most tagged "added for <quest>") and `Done`. Each spec is
`step(stage, w) -> Do`. The fetch variants re-implement sources per quest:
- `Take { obj, spots }`, `TakeAt`;
- `Withdraw`, `WithdrawN`;
- `Buy { npc, slot }`;
- `Kill { npc, drop }`, `KillAny`;
- `OpLocAny … gives`, `UseOnNpc … gives`, `Pick`.

Examples: sheep.rs's `SHEARS_SPOTS = [(3152, 3306)]`; the role's `bar_trip`/`coin_trip`.

## Proposal
```rust
pub enum Do {
    Need(errand::Goal),        // replaces Take/TakeAt/Withdraw/WithdrawN/Buy, Kill-for-a-drop, OpLocAny/UseOnNpc-for-an-item
    Talk { .. }, OpLoc { .. }, UseOnLocAt { .. }, Wear { .. }, OpHeld { .. }, Clear { .. }, Chain(..),  // quest-specific, unchanged
    Done,
}
```
- `Need(Have { SHEARS, 1 })`: the planner picks the spawn, a shop, the bank, or a Steel's desk, and quotes the ETA.
- Quest items with no general source (a quest-only spawn or a scripted drop) get a `SourceKind::Quest` entry in
  `items.json`, generated from the quest's content, with its stage gate as a requirement.
- Quest-specific `Do`s run as `step::Step`s with `owner = "quest:<id>"`. Their STEP lines replace the quester's
  bespoke stage timers. MAX_FAILS and MAX_STAGE become the step contract's owner budget.

## Contracts to keep (grep before changing)
- `.tui/quest-stuck.jsonl` rows and `bots/tools/quest-stuck.py`'s `why` patterns (`re.search(p, why)` at
  quest-stuck.py L49).
- The STUCK report fields the `quester`, `watchdog` and `debug` agents read (`.claude/agents/*.md`).
- `quest::role` drafting (`steel_quests`), guests, and survival tick semantics.

## Migration
Owned by the quester session: one quest per PR, starting with the fetch-heaviest ones (sheep, cook, hetty, imp). Each
keeps its unit tests and adds a golden plan for its `Need` goals.

## Live acceptance
- Quests completed per hour across Steels no lower.
- STUCK reports for fetch steps fall.
- No change to the STUCK file format.

## Open questions (unverified)
- Can random drop tables (imp beads) be planned as expected cost, or do they stay `KillAny` loops?
