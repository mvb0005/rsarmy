# Adamant, combat shifts, talisman farm, rune gear, Steels loot and Prayer

Moved verbatim from SKILL.md. Read when touching the slice 3-6 progression jobs.

## Adamant (slice 4, 2026-11-25; doc 11 (e) 4)
- **Ore:** `gen-fleet-sites.py` mines adamantite (Mining 70) where no hostile spawn reaches a rock, **the Wilderness included**
  (`ok_wild`), with webwalk risk ≤ 120 from the Quartermaster: `adamantite_lumbridge_swamp` (2 rocks) and
  `adamantite_pirates_hideout` (1 rock, Wilderness 54). Both bank at the Quartermaster's bank (every load to qm_in; a
  Digger carries only its pickaxe). Out: the hobgoblin mine (7 rocks, 24 hobgoblins 3-5 tiles away), the Dwarven Mine's 3
  (king scorpions 2-3 tiles, risk 152-161), Al Kharid (scorpions), Crandor and the Edgeville dungeon (no path), Karamja
  (no bank). A rock respawns in 800 ticks scaled by the player count (~700 ticks at 484 players): about 8 ore/h a rock.
- **Diggers:** the bar mix (`BAR_MIX` steel 4 : mithril 1 : adamant 1) deals adamantite a few Diggers. A Digger at Mining 70
  climbs off a short ore too (`ore_move` " (ore level)"), and a lower Digger refills its rock by ore demand.
- **Smelting:** only a 70+ furnace Smith smelts it (pick_recipe smelts it first). The Quartermaster keeps 6 coal per
  adamantite note (up to one 10-pack load, 240) back from smelters under 70 (`coal_reserve`).
- **Anvils:** adamant bars go only to anvil Smiths at 73+ (`smiths_bar`, `stock::bar_level`: the med helm). Stock: adamant
  scimitar 30 (75), med helm 30 (73); full helm, kite, legs and body 20 each wait for 77-88. With nothing under target a
  Smith can make, every target counts double (`RAISE`), so the anvils keep making steel and mithril kits.
- **Adamant levels / xp mode (2026-11-26):** with every piece at its raised target 8 of 12 Smiths gained nothing (1.5k xp/h each). Smithing
  xp is per bar (steel 37.5, mithril 50, adamant 62.5), so it is bar-limited. The **xp lead** (`fleet::xp_lead`: the online anvil Smith
  with the most xp under 88) alone smiths the best-xp stock piece its bars make (`stock::xp_piece`: dearest bar, then the biggest
  piece: platebodies), and the courier brings it bars the Smiths hold over `stock::XP_RESERVE` (adamant 300, mithril 1000, steel 4000;
  `anvil_short`, only when nothing else is short). The pieces stay in the lead's bank; they go to the Quartermaster only while its bank
  is under 2x target (`stock::wanted`). Live 99k xp/h for the lead (4 anvil Smiths made ~0 before). Gotchas fixed: `smith_ui` clicks the stock piece's "Make 10" before a held claim's "Make 1"; `anvil_short` appends the xp bars after the book's (an unfillable adamant bar must not hold them back); a Smith holding >= 5 usable bars skips the bar desk (`holds_bars_to_smith`).
- **Steels:** `duel::WEAPONS` starts with the adamant scimitar (slash style), so the book orders it from a 75 once a Smith
  holds 2 adamant bars. Pickaxes stay Nurmof's (rune for 45 of 79 Diggers); the adamant axe is not in the stock yet (the
  cross-pod axe drop is `MITHRIL_AXE` only).
- Watch: `state` → `fleet.qm.bars.adamantite`, `fleet.qm.ore_in.adamantite`, `fleet.stock.pieces.adamant_*`; log
  `YIELD mine 2104|2105`, `(ore level)`.

## Combat shifts (slice 3 pilot, 2026-11-25; farm.rs "combat shifts")
- Control `"combat_shifts": {"Fisher": 40, "Digger": 87}` (swarm pod; a plain number is the Fishers'): the first N of each
  job by sorted name are its pilots (`farm::SHIFT_JOBS`; the RC group's jobs never). Pilot i of a job's N starts at
  i x 86400/N s into each UTC day and lasts 2 h (stateless: survives reloads), so N x 2/24 are on at once per job (40
  Fishers 3-4, 87 Diggers 7-8): the pilot count is the cap. Coal at 87 Digger pilots: see docs/BACKLOG.md Done (item 2).
- **Diggers (2026-11-26):** a shift starts (a guild Digger: also at work underground, `farm::start_place`; food from the food desks first, 5-min postpone; bones buried on shift) on the surface with no ore and no ore notes held (right after a bank or QM
  hand-in; the Mining Guild's Diggers start when they surface at Falador east), never for a hub (Ardougne) site's Digger.
  Food: own bank, else the cooks' desk, else postponed (never the pantry: Fishing 68). Pickaxes are kept through the bank
  visits (`farm::shift_keeps`); no tool re-wield on shift; with its pickaxe worn it fights on the pickaxe tab (5576/5579/5577).
- Shift fighters run `duel::flick_frame` on their fight ctl (`farm::shift_flick`): Thick Skin at Prayer 1, zero drain.
- A shift starts inside the window (>= 20 min left) when the Fisher holds no raw fish (right after a fish-desk delivery).
  It keeps `Job::Fisher`; `fleet::think` calls `farm::shift_note` (before the events) and `farm::shift_tick`, and the
  Fisher arm of `fleet::plan` calls `farm::shift_plan`.
- **Kit (2026-11-28; supply.rs "kits for the combat-shift pilots", doc 11 slice 3):** pilots order house stock on the Steels' book
  (`farm::kit_tick` → `fighter_tick` `Orderer::Pilot`; ≤ `KIT_ORDERERS` 6 at once, on shift first, `farm::kit_rank`); a Smith withdraws banked
  pieces before smithing (bars only above the toll reserve); the courier delivers only on shift in the pen. `state` → `supply.kit`;
  logs `SUPPLY kit queue`, `SUPPLY order (shift kit)`, `SUPPLY smith withdraws`, `SHIFT guardian` (once a shift).
- Way in: food (anchovies, then shrimps: own bank first, else the cooks' food desk, whose owner keeps up to 6 anchovies
  inside its 20), the nearest bank (junk out, food and the whole banked kit in, one visit: `supply::bank_kit`), then the recruit pens
  (cows/chickens, after the farming Steels; goblins only when full). It fights with `duel::tick`: Attack 5, Defence 5,
  then the lowest; the unarmed buttons when bare-handed. No flee in the pen, no loot, eats below half hp.
- After the window: unwield the kit, bank it with the leftover food and loot at the nearest bank, then fish.
- Live: `state` → `farm.shifts` (pilots, windows_open, jobs{Fisher,Digger}, on[]: job, mins, gained, lv0/lv, pen, kit).
  A death on shift logs `DIED ... ; on shift, food N` (food at the last think: N = 0 is a bug). Log: `SHIFT start` /
  `SHIFT end: +X combat xp in M min (X/h)`. A hot reload restarts the shift record (gained counts from the reload). Kit: `on[].worn`, `kitted_on_shift`.

## Talisman farm (farm.rs pen `hobgoblins`, 2026-11-25; doc 11 (e) 5)
- Nature talismans only (no npc drops law in rev 274). The Wilderness hobgoblin mine, zone 3064-3116, 3734-3782, camp
  3088,3758; cap 6, gate hp 40 / att-str 25, first in `PENS` (the giants take the next 8). Food 6 like the giants; food bank
  and retreat at Edgeville (`food_bank`).
- Any pen takes talismans; law/nature are banked at once (`bankable_loot`) unless a runner load is due anyway (then they go
  with it), the rest with the next runner load.
- Check: `state` → `farm.kills_60m.hobgoblins`, `farm.talismans` (dropped, picked, banked, lost by kind). Logs:
  `TALISMAN <kind> dropped by npc N at X,Z`, `TALISMAN picked up|banked|lost`. Count the Steels in the zone, not the deal.
- After any swarm reload the Steels are stat-less for a while and walk to the open pens first; they're back ~10 min later.

## Rune gear from the Champions' Guild (supply.rs `guild_plan`, 2026-11-25; doc 11 (e) 6)
- Steels buy their own Guild-route orders (the Buyer has 0 QP; the door wants 32 both ways, varp 101; all 20 Steels have
  ~61). Scavvo (npc 537, 1,3191,3351): rune sword 20,800 (the weapon; WEAPONS head), chainbody 50,000, platelegs/plateskirt
  64,000 (Defence 40). Valaine (536, 1,3193,3361): adamant platebody 16,640 (Defence 30). The .inv third field is the
  restock rate (ticks), not a price. Stock 1, restock 10,000-15,000 ticks (1.7-2.5 h) at `tick % rate == 0`.
- Flow: order (`order_for` Route::Guild, only when it beats the Smiths' and the Buyer's piece) → claim (one Steel per ware) →
  coins from the Treasurer (rcarmy's coin_out partner block, `guild_coins`) → webwalk up (door rule `championdoor` in
  gen-webwalk.mts) → Shop → wear → bank the replaced piece → back. A bought or sold-out ware is left alone 20 min (`GUILD_RETRY`,
  marks in `.tui/rune-next.json`, survive reloads). Coins over 15k with nothing open are banked and withdrawn for the next buy.
- Sold out reads "You don't have enough coins": the empty slot's price is above stock-1 price. Guild orders sit on the book for
  hours by design (stock 1, 80-150 min restock): an old Guild order with no progress is not a fault; check `supply.guild.buys`.
- Cap: `GUILD_CAP` 1.5M, ledger `.tui/rune-buys.json` (survives restarts). Deaths: at most 3 pieces (weapon, body, legs), the
  3 priciest a Steel holds, so death.rs2 keeps them anywhere (rune is worn at the Wilderness pen too).
- Check: `state` → `supply.guild` (spent, bought by item, buys, visits, misses, claims, next, coins). Logs: `RUNE claims`,
  `RUNE buying`, `RUNE buy <item> <price> for <Steel>`, `RUNE miss <item>: sold out`, `RUNE coins from the treasury`.
- After a map change: regenerate webwalk in the shared checkout and `scripts/swarm.sh webwalk-deploy` (the live bots
  render on the webwalk pod).

## Steels' loot, Prayer 43, the loot runners (2026-11-25, farm.rs "loot and Prayer", courier.rs `loot`)
- **Pickup** (`farm::is_loot`, every pen): coins, runes, arrows, herbs, uncut gems, limpwurt, key halves, rune javelins,
  adamant/rune drops, talismans, bones, and the pen's own item. The junk (iron/steel gear, beer, goblin mail) stays down.
  Before this the pickup wanted only `pen.loot`, and the giants (`loot: 0`) took nothing but talismans (Ivo Steel).
- **Bones by Prayer** (`PROTECT_PRAYER` = 43): below 43 a Steel takes its own kills' bones before the next target and buries
  every bone held at once (never kept or banked). At 43+ bones are loot and go with the runner's load.
- **Hides** are kept only in the cows pen. 15 of 20 Steels had carried 13 hides each into the giants and the Wilderness.
- **Runners:** one guild Fisher per pen (`loot::draft`: most hp, not on a shift) becomes a `Job::Carrier` tagged `loot_giants`
  or `loot_hobgoblins`. At the giants (an Iron Oath toll pen) an online Oath Hide Runner with base Hitpoints ≥ 30
  (`MIN_TOLL_RUNNER_HP`) takes over instead; a weaker *army* runner goes back to hide running (`weak_toll_runner`), a guild
  Fisher never does. `courier::special` keeps it, like the food couriers, out of the carriers target, the shipper, the
  deliverers and the weapon orders. It banks everything at the Edgeville booth, then stands at its meet spot with an empty pack:
  - giants: 3097,9872 by the trapdoor (risk 6). 3110,9907, past the north door, took Bo Chandl (16 hp) to 7 hp on the way;
  - hobgoblins: 3088,3722.
- **The trade:** with ≤ `WTS_AT` (6) free slots and a load of ≥ `LOAD_MIN` (4) slots, a Steel walks to the spot while the runner
  is open (`open_to`). The load (`runner_load`) is everything not kept; coins stay (they fund the rune gear buys). It says
  `wts loot <slots>`, the runner answers `<name> trade me` or `<name> no loot`, and one ToOwner trade moves the published offer
  (`loot::offer`: both sides read the same load). The Steel then walks back to camp. It gives up after 5 min and uses the bank
  rule for 10 min. A runner closed or missing: the old bank rule at ≤ 2 free slots, now from the dungeon too.
- **Check:** `state` → `fleet.loot_runners.<pen>` (runner, open, loads_60m, loads_banked, items_taken, banked by obj) and
  `farm.fighter_kills_60m`. Logs: `LOOT due`, `LOOT gave`, `LOOT RUNNER answer|took|bank|banked load #n`, and the status line
  `LOOT RUNNER <pen> · … loads in the last hour …` every 3 min. Burying shows on `FARM buried bones` (every 10th) and in
  `duel.bots[].pray`.
