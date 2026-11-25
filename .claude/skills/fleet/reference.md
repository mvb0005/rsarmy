# Fleet reference (moved from SKILL.md to keep it lean)

Hot reloads in here are now keeper deploys (`scripts/swarm.sh deploy`); the effects on desk partners and per-bot
memory are the same: a deploy resets in-memory desk partners and per-courier memory.

## Fish desk and lines (2026-11-17)
**Fish desk:** `fleet.cooks` cooks (control file; default 6) are drafted from the fishers with the best cooking. They stand
on the Rimmington range's approach tile (2969,3209), inside the range room (x 2963–2970, z 3209–3216; `cook_wait` 2969,3218 is outside its north door, so a cook arriving there must walk in).
- A full fisher joins the one shared `fish_line` only while it's shorter than 2 per cook in the room; otherwise it drops
  its catch. The next idle cook takes the head, and the fisher trades over all its raw shrimp and anchovies.
- The cook cooks one fish per `UseOnLoc` and drops the food. Cooks carry **nothing**, so a 27-fish load always fits.
- A fisher gives up after 120 s and drops its catch.
- Status lives at `fleet.fish_desk`; events look like "fish desk: <cook> ← N raw fish from <fisher>".

**Lines** (`swarm::line`, `bots/tools/gen-lines.mts`) put waiting bots on precomputed tiles, the way the RC runners wait
round the altar: position k stands on tile k. To give another desk a line:
1. Add `{"head": [x, z], "box": [x0, z0, x1, z1], "skip": [[x, z]]}` under `lines` in `gen-fleet-sites.py`. Head is the
   tile beside whoever serves the line; skip the server's own tile.
2. Run `python3 bots/tools/gen-fleet-sites.py && scripts/gen-routes.sh fleet`. It must print `ok line <name>: N tiles`.
3. In the waiting loop, call `crate::line::stand(name, k, w, out, &mut moved)`, with k = the bot's index in the queue.

**Rimmington range room pitfalls:**
- The range is `forceapproach`: it can only be used from the west, at (2969,3209).
- The Rimmington fireplace never cooked, so it isn't used.
- Bots idling within 6 tiles of the range stood outside the room's east wall at x=2971. Use the room box.

## Bronze smiths (2026-11-17)
`fleet.smiths` smiths (default 4) are drafted from online Diggers carrying ≥5 coins. They get the accounts that the
iron pipeline needs to Smithing 15. Each loop (`smith_plan`):
1. At the Varrock SE mine, pick up the copper and tin the Diggers drop (`TakeObj`), up to 13 of each. Mine it if
   there's none on the ground.
2. At the Lumbridge furnace, smelt one bar per use.
3. Buy a hammer (Lumbridge general store, stock index 6) if needed.
4. At a Varrock west anvil, "Make 10" of the item with the most bars per item: dagger, scimitar from level 5,
   warhammer from level 9.
5. Drop the products and go back to the mine.

About 250 xp per loop.

**Engine facts that cost a deploy:**
- Using ore *on* a furnace smelts **one bar, with no menu** (`smelt_ore_single`). The "Smelt 10" menu only opens from
  the furnace's own op. A "wait for 10 bars" after it timed out at 45 s per bar.
- The anvil's use opens the main `smithing` interface (994). Make 10 = `inv_button3` on `smithing:columnN` (1119+)
  with the product's obj and slot.
- Any client op packet (drop, wield, click, non-op walk) runs `clearPendingAction` → `closeModal` → **clears the weak
  queue**, which cancels smelting and cooking loops. Send nothing while a loop runs.
- No town has a furnace, an anvil and a bank close together (Falador furnace 26 from its bank, Varrock west anvils 11).

## Iron, the trade engine, the treasury, pickaxes (2026-11-17)
**`swarm::desk` (desk.rs) is the trade engine for every new desk.** Don't hand-roll a trade loop. You give it a
`DeskSpec` (name, flow to the owner or to the partner, spot + radius, timeout, requeue rule), call `owner_tick` from
the owner's think at the spot and `partner_tick` from the partner's.
- Success is the owner's per-item inventory delta, never "the window closed".
- Each trade logs `RATE desk <name> <owner> ↔ <partner>: … trade Nt`.
- Status is in `fleet.desks`. The army desks can move onto it one by one (peer rsarmy-3f reviews).

**Iron sites:**
- Varrock SE and Rimmington Diggers bank their own ore and bring 150-note batches to the Quartermaster.
- The western hub (Ardougne zoo, Fight Arena) banks locally; get there by boat (nav `_boats`, 60 coins).
- Bots short of the fare pickpocket it at Lumbridge (`earn_fare`).
- Western re-tool is at the Port Khazard shop.

**Smiths at Smithing 15+ (`iron_plan`):**
1. Take ≤300 iron-ore notes at the Quartermaster's `qm_iron` desk.
2. Un-note them at the Falador west bank.
3. Smelt at the Falador furnace (2975,3368), one use per ore. Half fail without a ring of forging.
4. Bank the bars. The anvil Smiths (a separate role at Varrock west) make the book's orders, else the stock's next
   piece (`stock.rs`, since 2026-11-25; iron platebodies for xp are gone).

**The treasury:**
- The Treasurer (a former thief) stands at the thieving spot.
- `coin_in`: a thief with ≥2,000 coins hands them all in.
- `coin_out`: a worker that registered a target total in `fleet.coin_need` gets the shortfall. Registering the
  target, not the amount, is what stops double payment.

**Pickaxes (`pickaxe_trip`):**
- Mainland Diggers buy the best tier their Mining allows: steel 6, mithril 21, adamant 31. Rune is off.
- The route is coins → the Dwarven Mine trapdoor (3019,3450) → Nurmof (2998,9844) → the ladder up (3019,9850).
- An out-of-stock tier is skipped for 15 min.
- Bots can't wield steel+ at Attack 1. The mining script takes the best pickaxe held, so tiers ride in the
  inventory, and `KEEP` holds every tier.

**Gotchas:**
- **Never call a function that takes `sh` inside an `if let`/`match` whose scrutinee locks `sh`.** In Rust 2021 the
  guard temporary lives through the whole block, and `std::sync::Mutex` isn't re-entrant. Bind it with `let` first:
  `let t = treasurer(&sh.lock().unwrap()); if let Some(t) = t { desk::partner_tick(.., sh, ..) }`.
  2026-11-17 19:33: the first thief at the new coin desk froze every rcarmy thread, and all 487 bots dropped.
  Grep before pushing: `grep -n "if let .*sh\.lock()\|match .*sh\.lock()" bots/crates/swarm/src/*.rs`.
- `gen-routes.mts` exits 1 when a route FAILs. `gen-routes.sh fleet` must still run `gen-lines.mts`, or `_lines` and
  `_boats` vanish.
- A route's start tile is a nav waypoint.
- A site is "unreachable" only if Lumbridge (with fares) can't reach it.
- Only deaths while walking a route block roads.

## Generic couriers (Job::Carrier, 2026-11-18)
Design: docs/COURIER.md. Code: bots/crates/swarm/src/courier.rs. ADR in docs/DECISIONS.md.
- Control `"fleet": {"carriers": 3}` (default 3). They're drafted from online Thieves with Thieving ≥ 46 (the Ardougne
  druid tower's lock). Status: `scripts/swarm.sh state` → `fleet.carriers` gives phase, magic level and xp, hp, food and casts left.
- Phase 1 trains Magic to 50: strike spells (`Action::CastOnNpc`, OPNPCT, one cast per action) on the Falador-farm
  chickens (npc 41, hit 0) and cows. The staff of air comes from Zaff (memberstaffshop **slot 3**). Zaff stocks 2,
  so a sold-out courier buys air runes for 15 min. Food is the cooks' dropped shrimps at the Rimmington range.
- Runes come from two shops, Betty (Port Sarim, 0.1×–5.1× cost) and Aubury (Varrock, 1×–6×). Batches are budgeted at
  the cap, and coins come from the treasury in 4-batch lumps. Each shop restocks only 600 runes an hour, and every strike
  takes a mind rune. So `FAIL shop at npc 583/553: out of stock` is expected: the courier marks that rune short there for
  10 min (courier.rs `SHORT`), casts what it holds, then buys elsewhere. Every courier at "rune shops sold out" means
  supply is the limit (docs/COURIER.md).
- A courier frozen in one state with no log lines: look for a lock held across a second `lock()` of the same static.
  The crate is Rust 2021, where an `if let X = M.lock()…` guard lives to the end of the block (the BOUGHT deadlock,
  2026-11-18). A hot reload then restarts those sessions fresh ("not ready").
- A hot reload resets the per-courier Zaff memory, so a staffless courier walks to Zaff once more.
- `Job::Courier` is a different role: the RC bank pipeline's note carrier.


## Coal, mithril and steel (toolkit 10 phase 3, 2026-11-22)
- **Sites:** `gen-fleet-sites.py ore_sites(ore)` reads `mine.dbrow` (rocks, level, output) for iron, coal (30) and mithril
  (55); every site carries `ore` and `cert` (the obj pack's `cert_<ore>`) and a `haul_bank`. Coal and mithril keep a safe
  rock when its neighbour is unsafe (`partial`) and skip the Ardougne hub (only iron has couriers and smelters there).
  `trades` (the QM's note stacks) and `recipes` (smelting.struct) are generated too; `fleet.rs qm_trades()` reads them.
- **Diggers split by demand:** `ore_shares` = the 4 steel : 1 mithril mix (`BAR_MIX`) turned into ore need by the recipes
  (iron 4, mithril 1, coal 12), scaled by how far the QM stock is under need x `ORE_GOAL`; `best_site` deals Diggers to
  the shortest ore, `rebalance` moves a surplus Digger ("ore demand" event). Iron stock full means no Diggers on iron.
- **Smelters** (`iron_plan`): `pick_recipe` = steel or mithril (fewest bars against the mix) when a full pack's ore and
  coal are in reach, else plain iron. A pack is 9 iron + 18 coal (steel) or 5 mithril + 20 coal (mithril); with 2+ coal in
  the pack an iron ore smelts to steel (smelting.rs2), so iron packs never carry coal. The QM desk (`qm_smelt_load`)
  hands the notes for up to 10 packs. Status: `fleet.qm.stock/ore_in/bars` by name.
- **Bar desk** (`bar_out`): the questing Steels' unnoted bars. `bar_need` is name -> (bar obj, count); the keeper is the smith holding the most bars of any type.
- **Bar carry (2026-11-23, replaced the unnoted ferry):** furnace Smiths stay at Falador, anvil Smiths at Varrock west, Carriers move
  the bars as ONE NOTED stack (cert = bar id + 1: 2352/2354/2360). A Carrier registers `fleet.bar_carry` (courier.rs `carry_plan`)
  and waits at BAR_SPOT; the keeper (`note_keeper`, pinned as `bar_note` desk owner) banks and withdraws the bar as notes only once
  the Carrier is there, then hands the stack at desk `bar_note` (radius 4, load `(cert, 0)` = offer-all). At the station the Carrier
  owns `bar_anvil` (≤ `BAR_GIVE` 60 notes per Smith short of that bar); the anvil Smith deposits the notes (un-noted) and withdraws
  bars. `ferried` = `bar_anvil` moved. Why the ferry stalled: the Carrier's `keep()` lacked bars, so its plan DROPPED every
  load ("drop junk" at the bar spot), and the keeper's desk was gated on holding bars, so a whole-pack offer stopped its ticks
  before "Accepted trade." and booked done trades as "closed without the load". Gate owners on the open turn, never on the pack.
