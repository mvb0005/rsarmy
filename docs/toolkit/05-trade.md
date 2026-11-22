# Slice 5: one trade engine

**Goal:** every player-to-player hand-off runs on `desk.rs` (one op per side, the window-gap guard, success by item
delta, benching, requeue rules, RATE lines). Desks become planner nodes: a **source** for `Have`, a **sink** for
`Deliver`. This finishes the 2026-11-17 audit's step 5.

## Scope
**Deletes:**
- army: `TradeCtl`, `runner_trade`, `desk_tick`/`desk_tick_pub`, `TradeQ`, `desk_item`, `desk_trade_done`, and
  `enum Desk`'s routing;
- fleet: `FTrade` and its four loops: `partner_tick`, `qm_tick`, `cook_tick`, `fish_give_tick`;
- rcarmy `session()`: the per-item counters that are hidden desk success checks (`ess > ess_prev` for the Crafter and
  Ferry, `tal > tal_prev` for rescue/return, `certs > cert_prev` for collect/stage, `mule_have > mule_prev`,
  `notes > notes_prev` for BankFerry and Courier). `desk.rs` already measures success by delta;
- `Shared.rescue_q`, `return_q`, `mule_q` and the other per-desk queues, which become `Shared.desks[name]`.

## The map (every desk today → a `DeskSpec`)
| today | owner | flow | load | notes for the spec |
|---|---|---|---|---|
| `Desk::Crafter` | Runelord | ToOwner | essence 27 | tick-perfect (below) |
| `Desk::Ferry` | Ferry | ToOwner | essence (a hauler's 27) | owner then carries it in to the crafter |
| `Desk::Bank` | BankFerry (empty bank) | ToOwner | essence notes | at Falador east |
| `Desk::Varrock` | collecting Courier | ToOwner | essence notes | Varrock east |
| `Desk::Courier` | Falador Courier | ToOwner | essence notes | courier to courier |
| `Desk::Rescue` | Ferry | ToPartner | talisman 1 | crafter thrown out without a talisman |
| `Desk::Return` | Ferry | ToPartner | talisman 1 | back to the rescue donor |
| `Desk::Collect` | body collector | ToOwner | body talisman notes | Falador west |
| `Desk::Stage` | body collector | ToPartner | 1 body talisman note | to a BankFerry |
| `Desk::Mule` | Mule | ToOwner | runes + coins (all stacks) | **owner asks** (an open bank makes it busy to requests) |
| fleet QM kits | Quartermaster | ToPartner | clay/copper/iron notes | already partly on desk.rs (`qm_iron_desk`) |
| fleet Gatherer → QM | Quartermaster | ToOwner | ore notes | |
| fish desk | Cook | ToOwner | raw fish | a line (`swarm::line`) of fishers |
| already on desk.rs | Cutler (knife), Treasurer (coin in/out), bar keeper, hide desk, supply, courier pickup/law | — | — | keep |

**New `DeskSpec` features this needs:**
- `asks: Owner | Partner`, for the Mule (owner asks);
- `on_receive` hooks for owner-side follow-ups in the same frame (the Crafter crafts the instant essence lands);
- a `Line` placement policy (the fish desk's fixed queue tiles);
- multi-object loads (the Mule's runes + coins).

## The Crafter (last, its own deploy)
Its cycle is the project's tick-perfect template: 8 ideal / **8.2 measured** ticks (TT + RATE lines on
`World.frames`). It depends on:
- login order: givers before the Crafter (rc-army skill);
- crafting on the frame essence lands (`rcarmy.rs` ~L218–233);
- `delay_over` with stale-frame handling;
- the one-answer-per-request rule.

The port keeps all four, in order, as the desk's `on_receive` and answer policy, and is accepted only if RATE stays
≤ 8.2 ticks over 30 min.

## Owners as Leases (`toolkit/control-plane.md`)
Each desk's owner holds a `coordination.k8s.io` Lease (`desk-<name>`, holder = the bot, 60 s, renewed every 15 s by
its process). A deploy or reload keeps the owner, so there's no re-pick storm. `kubectl get leases -l
rsarmy.dev/kind=role` lists every owner. An expired Lease is taken by the Role's pick rule, with a `LeaseTaken`
event. `Shared.desks[name].owner` becomes a cache of the Lease.

## Desks in the planner
`known.desk_stock(desk, obj)` (slice 2) plus the desk's queue length gives a source cost of
`travel + queue × measured cycle + 8t`. `Deliver { to: Sink::Desk }` compiles to "walk within 4 tiles of the owner,
then `partner_tick` until the delta". That walk-before-asking rule exists because the server drops an op on a player
outside the 15-tile view (failure catalog).

## Migration (one desk per deploy, RC desks on `swarm-rc`)
1. Fleet: the QM Gatherer desk, then QM kits (`partner_tick`/`qm_tick` gone).
2. Fleet: the fish desk (`cook_tick`/`fish_give_tick` gone), with the Line policy.
3. Army: Varrock → Courier → Bank (the note pipeline), then Ferry.
4. Mule (owner-asks), then Collect/Stage (body), then Rescue/Return.
5. Crafter, alone, in its own deploy, gated on RATE.

## Tests
- `desk.rs` unit tests per new feature: owner-asks, on_receive, line placement.
- A harness replaying RATE traces from the army logs (pick → request heard → window → confirm → done) against the
  new owner tick, asserting the same frame offsets.

## Live acceptance
- Each desk: trades/h ≥ before (counted from its log lines), declines no higher, and its PANIC/benching lines no
  higher.
- Crafter: RATE avg ≤ 8.2 ticks; `xph_60m` within noise. Quote the runner count, trades/h, declines and tick ms
  (rc-army skill).
- Triage: no new `trade-watchdog` or `desk-fail` clusters.

## Risks and rollback
- **The RC pipeline is the main xp source.** Every RC desk deploy is one desk, checked within 60 s on its log lines,
  and reverted by image (`swarm.sh deploy <prev sha>`, no logouts).

## Open questions (unverified)
- Are the rescue/return talisman flows still live (body runes since 2026-11-18)? If unused, delete them instead of
  porting.
