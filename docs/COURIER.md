# Generic courier (design, 2026-11-18)

One courier role that moves **any items** from where they pile up to where they're needed. It replaces the
special-purpose carriers one by one: the iron Hauler's walk to the Quartermaster, the RC bank pipeline's `Job::Courier`,
the bar desk keeper's walks, and the body talisman collector. It runs inside rcarmy, like every role (one system, not
parallel ones).

## Why now
- 81,402 iron ore sits in 22 Ardougne-hub Diggers' banks (2026-11-18 saves), while the 4 Falador/Varrock iron smiths
  (Smithing 52–53) are starved: the Quartermaster holds 27 notes and hands out at ≥ 28.
- Web walking now plans boats and teleport spells, with tick ETAs and a risk number per trip.

## Fleet shape (user, 2026-11-18)
About **3 couriers** (`Job::Carrier`, control `"fleet": {"carriers": 3}`), drafted from the best Thieves (Thieving
≥ 46, for the druid tower's lock). **By default they farm law runes.** They deliver only when a shipment has a
**large** batch waiting (`min_load`), and the whole batch goes on a risk-0 leg.

## Model
A **shipment** is a standing order:

| field | meaning |
|---|---|
| `name` | `ardy_iron` |
| `items` | objs that move, noted where they can be (`cert_iron_ore`) |
| `from` | a pickup: a **desk** the courier owns at a spot (sources queue and hand in, `desk::Flow::ToOwner`), or the courier's own bank |
| `to` | a dropoff: the receiver's desk (the Quartermaster's, with the courier as partner), or the courier's own bank |
| `want` | when the receiver needs more (Quartermaster stock under N) |
| `min_load` | a shipment goes only once this much is waiting: deliveries are bulk (user) |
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

## Courier abilities (training), built: courier.rs
A new courier trains to **Magic 50**. That's combat 27 at hp 10 (world.rs combat_level), which the druids ignore, and
it unlocks Falador Teleport on the way. It uses strike spells on the Falador-farm chickens (max hit 0) with a staff of
air from Zaff (1,500 gp, treasury coins), so the only runes it buys are the spell's others, from Betty in Port Sarim.
A batch is 100 casts (≤ 300 of any rune), bought only when the last is spent. Food is the cooks' dropped shrimps at the
Rimmington range: it never casts under 3 pieces and carries 5. The tick-eater runs every frame, and out of food at
≤ 4 hp it escapes to the nearest bank. `Action::CastOnNpc` sends OPNPCT (npc slot + spell component, e.g.
`magic:wind_strike` 1152), one cast per action. Shops now buy 10/5/1 toward an `AtLeast` target.

**Rune supply is the limit, not cast speed (measured 2026-11-18).** Betty stocks 1,000 of each rune and restocks 1 per
10 ticks (600 an hour), and every strike takes a mind rune. So one shop feeds about 600 casts an hour between all the
couriers. Three of them drained her fire and mind by Magic 25 (825 "out of stock" fails). The couriers now use two
shops, Betty and Aubury in Varrock (same slots, priced 1×–6× instead of 0.1×–5.1×). A courier left short at a shop
marks those runes there for 10 minutes. It casts any partial batch it holds first, then the best strike some shop can
still sell a full batch of, bought at the nearest such shop. Measured over 15 minutes: 2.6k–7.2k xp/h per courier,
about 21 h to Magic 50 (10.6k xp/h while the fire runes last). **The user chose to stay on the shops (2026-11-19)**:
no mind runes from the RC army.
Overnight (10.5 h) they went from Magic 25-27 to 43-45, at 4.3-5.2k xp/h each, with no escapes or deaths. Combat
spells give hitpoints xp, so they're already at combat 27-29, above the druids' line. Then (user, 2026-11-19: "buy more
expensive runes") they added the bolts (chaos) and wind blast (death), from the 1,000-rune chaos and death stocks at
both shops that the strikes never touch. Wind blast at Magic 41 takes 1 death rune with the staff, for 25.5 xp. That
measured 31.6k xp/h for the three together (10.5k each), up from 14.3k. A courier skips an npc for 30 s after a cast on
it gains no xp.

## Build order
1. `Action::CastOnNpc` + magic training for the courier (gates 3–5 apply).
2. `courier.rs`: shipments, the cycle, gates 1–4, the status JSON (`fleet.courier`: shipment, load, leg, ETA, refusals).
3. `ardy_iron`: hub Diggers to the pickup desk, the Quartermaster's desk as dropoff, laws from the Steels.
4. Move the other carriers onto it (Hauler delivery, bar keeper, RC `Job::Courier`) one at a time, measured.

## Built (2026-11-20/21): ardy_iron, bank to bank
- One courier at a time (`courier::shipper`: the first online Carrier) collects at the Ardougne south bank (iron_zoo's
  haul bank, desk `iron_pickup`): the hub Diggers withdraw their iron as notes and hand them all over (no load cap).
- **Bank to bank (user, 2026-11-21):** banks are per account and shared, so the courier banks the notes at the pickup
  and withdraws them at the Falador west bank beside the Quartermaster. It never travels loaded; a courier holding notes
  anywhere else banks them first.
- **Teleport for speed (user):** before the Falador leg it gets Falador Teleport's runes (1 law, 1 water, 3 air: the
  renderer doesn't count the staff). Laws come from the Steels, who keep theirs banked: up to 3 are called, fetch them
  and walk to the courier (desk `law_in`; user: "feel free to move the fighters"). No laws to be had → the boats.
- Ships while the Quartermaster holds < 3,000 iron notes. First run: 178,208 notes delivered (2026-11-21).
