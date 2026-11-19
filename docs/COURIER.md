# Generic courier (design, 2026-11-18)

One courier role that moves **any items** from where they pile up to where they're needed. It replaces the
special-purpose carriers one by one: the iron Hauler's walk to the Quartermaster, the RC bank pipeline's `Job::Courier`,
the bar desk keeper's walks, and the body talisman collector. It runs inside rcarmy, like every role (one system, not
parallel ones).

## Why now
- 81,402 iron ore sits in 22 Ardougne-hub Diggers' banks (2026-11-18 saves), while the 4 Falador/Varrock iron smiths
  (Smithing 52–53) are starved: the Quartermaster holds 27 notes and hands out at ≥ 28.
- Web walking now plans boats and teleport spells, with tick ETAs and a risk number per trip.

## Model
A **shipment** is a standing order:

| field | meaning |
|---|---|
| `name` | `ardy_iron` |
| `items` | objs that move, noted where they can be (`cert_iron_ore`) |
| `from` | a pickup: a **desk** the courier owns at a spot (sources queue and hand in, `desk::Flow::ToOwner`), or the courier's own bank |
| `to` | a dropoff: the receiver's desk (the Quartermaster's, with the courier as partner), or the courier's own bank |
| `want` | when the receiver needs more (Quartermaster stock under N) |
| `max_load` | the most the courier carries in one trip (the user's "0 chances with big loads") |

The courier cycle: pick the most-needed shipment whose source has stock, then Travel to the pickup and collect up to
`max_load`. Then the **pre-departure gate**, then Travel to the dropoff, hand over, and Travel back empty.

Sources plug in per shipment. For `ardy_iron`: a hub Digger with banked iron withdraws it as notes, and it joins the
courier's pickup desk while the courier stands there (the hub path never withdraws today).

## Hard safety gates (user, 2026-11-18)
A dead courier keeps 1 note of a stack (death.rs2 `move_priciest_item_on_hero_to_death` moves 1), so the load is lost.
1. **Loaded legs only at risk 0** for the courier's real caps (hp, combat, food, runes). This is a webwalk render, not a
   guess. With a load the planner refuses anything above 0. Empty legs use the normal `MAX_RISK`.
2. **Load cap per trip** (`max_load`), so a worst case stays bounded even on a risk-0 path. Random events can still
   happen: `general_macro_events`, 4% per 5 min, and swarms and triffids attack anyone.
3. **Food always:** no departure without the food it needs. Its eater runs every frame (quest::survive Eater).
4. **Escape plan:** any hit while loaded, or a hostile in reach, aborts to the nearest bank (`survive::refuge`) and
   **banks the load**, then the courier carries on from there. A death suspends every shipment and alerts (HELP + TUI).
5. **Runes in small batches:** a courier that teleports carries runes for a few casts, never its stock.

## Ardougne to Falador, measured (webwalk, 2026-11-18)
| profile | route | ETA | risk |
|---|---|---|---|
| combat 3, hp 10 (a Thief) | boats via Brimhaven, Karamja, Port Sarim | 376 t | 56 |
| combat 39, hp 39 (best Steel) | same | 351 t | 32 (jungle spiders by the Brimhaven dock) |
| combat ≥ 89 | same | 350 t | 0 |
| Magic 37 + 1 law, 3 air, 1 water | **Falador Teleport** + 21 tiles | **15 t** | **0** |

So the first courier teleports. Laws: **96 held** (8 each on 12 Steels, Monk's Friend). Later the Ardougne
chaos-druid tower: 7/128 drops of 2 laws (about 1 per 9 kills), druids level 13 that ignore combat > 26, a Thieving 46
lockpick door that opens freely from inside, and a trap that does hp/10.

## Courier abilities (training)
A courier with no shipment it can do safely trains toward one: Magic 37 first (strike spells on
Falador-farm chickens; runes from Betty at Port Sarim, ≤ 100 at a time; food from Wydin's). This needs a new
`Action::CastOnNpc` (OPNPCT: npc slot + spell component, e.g. `magic:wind_strike` 1152).

## Build order
1. `Action::CastOnNpc` + magic training for the courier (gates 3–5 apply).
2. `courier.rs`: shipments, the cycle, gates 1–4, the status JSON (`fleet.courier`: shipment, load, leg, ETA, refusals).
3. `ardy_iron`: hub Diggers to the pickup desk, the Quartermaster's desk as dropoff, laws from the Steels.
4. Move the other carriers onto it (Hauler delivery, bar keeper, RC `Job::Courier`) one at a time, measured.
