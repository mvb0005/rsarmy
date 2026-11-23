# 10: Group combat — gear, targets, supply, prayer

User, 2026-11-22: "start working up to group combat. Equip our bots with the best armor we can craft and they can wear
and identify drops we should go after. Also a supply workflow that can keep the bots stocked without them losing
efficiency killing." And: "research and probably test extensively how to prayer flick."

## Where we start (measured 2026-11-22)
- **Fighters:** the 20 Steels (job Duelist). Attack 44-58 (avg 49), Strength 40-56 (45), Defence 17-45 (30; DEF_LAG 10
  behind Attack by design), HP 38-52 (42), Prayer 15. They wear **no armour**: quest robes, gloves, a scimitar (5
  mithril, 4 steel). They train at the Lumbridge cow/chicken pens (farm.rs) between quests.
- **Gear supply today:** supply.rs v1 — one Buyer (Flint), a demand book for scimitars only (Zeke's ladder), delivery by
  trade. docs/COMBAT.md "Supplies" sketches v2 (shops.json catalog, generic book, Quartermaster as store, smiths as
  producers); not built.
- **Production:** 12 Smiths (Smithing 63-72) smith iron platebodies for xp from the Quartermaster's ~68k iron notes;
  nothing collects the output. 41 Diggers (Mining 68-71) mine iron/copper/tin only — **no coal or mithril site**, so
  steel and mithril bars are impossible today. Steels' Crafting 15-20 (leather training); hides are banked unused.
- **Food:** 29 cooks (Cooking 66-86), 95 fishers, 18k raw fish in; the cook_food desk serves gatherers. No fighter food
  flow; Steels eat what they carry. No Herblore, so no potions.
- **Money:** the treasury holds ~8.76M coins.
- **World:** members (WorldConfig default `members: true`; drop scripts branch on `map_members`).

## The armour we can self-supply
Smithing levels (smithing.dbrow; bars: body 5, legs 3, kite 3, chain 3, full helm 2, sq 2) and Defence to wear
(levelrequire tier scripts):

| metal | bar (Smithing, ore) | full helm · kite · legs · body (Smithing) | wear (Defence) | us |
|---|---|---|---|---|
| iron | 15 · 1 iron | 22 · 27 · 31 · 33 | 1 | now |
| steel | 30 · 1 iron + 2 coal | 37 · 42 · 46 · 48 | 5 | needs coal |
| mithril | 50 · 1 mithril + 4 coal | 57 · 62 · 66 · 68 | 20 | needs coal + mithril ore; Smiths 63-72 can make all but some bodies |
| adamant | 70 · 1 adamant + 6 coal | 77 · 82 · 86 · 88 | 30 | Smithing too low: drops / shops |
| rune | 85 · 1 rune + 8 coal | 92 · 97 · 99 · 99 | 40 (body needs Dragon Slayer) | no |

Leather (Crafting: gloves 1, boots 7, vambs 11, body 14, chaps 18; hard body 28; studded 41/44) is for rangers later.
**So:** every Steel at Defence ≥ 20 wears mithril (helm, kite, legs; body for Smiths at 68+), the rest steel, once the
Diggers mine coal and mithril. Adamant comes from drops and the Buyer.

## Targets (drop tables in content/scripts/drop tables; npc stats from all.npc)
| npc | hp · att/str/def | why | notes |
|---|---|---|---|
| hill giant (`giant`) | 35 · 18/22/26 | big bones (Prayer), herbs (`randomherb` 7/128), runes | first group target: safe for every Steel |
| moss giant | (verify) | runes (law/nature/death/chaos), black sq shield, steel bars, herbs 5/128, gems | second target, value |
| chaos druid | 20 · 8/8/12 | herb-heavy (verify) | Herblore feedstock (doc 08: Herblore blocks 3 quests) |
| jogre | 60 · 43/43/43 | big bones 1-3 | Karamja |
| lesser demon | 79 · 68/70/71 | value, rune items | needs mithril + protect from melee: the prayer-flick target |
Multi-combat zones: content/maps/multiway.csv (the engine loads it, GameMap.ts ~58) — check each spawn before sending a
group. Generate a `drops.json` (expected value per kill, bones, herbs; per npc) instead of reading scripts by hand.

## Supply without leaving the fight
Fighters never walk to a bank: a **field quartermaster** (a non-fighting bot stationed out of aggro range beside the
group) holds food, potions, spare gear and takes loot.
- **Ask in chat** (doc 09): a fighter under its food floor says `wtb <food> <n>`; the field QM answers `<name> trade me`
  and trades between kills (desk.rs ToPartner; the trade happens when the fighter's target is dead, so no kill time is
  lost). Loot goes the other way (`wts big bones 20` → ToOwner).
- **Restock**: the field QM banks loot and refills by bank-to-bank (deposit at the field bank, withdraw at the home bank;
  memory "bank to bank") or a runner with a teleport; food from the cook_food desk's stock, gear from the armour book.
- **Measure** kills/h per fighter with and without the field QM; the goal is ≥ 95% of the no-supply kill rate.

## Phases
1. **Gear knowledge** (toolkit slice 2 shape): generate `gear.json` from content — every wearable: slot, wear levels,
   bonuses, and its sources (smith recipe, craft recipe, shop, drop). A fighter computes its best wearable per slot.
2. **Armour book**: supply.rs v2 — a demand book for any ware (weapons + every armour slot), a stock at the Quartermaster,
   delivery by desk; the receiver equips (new: equip on receipt for all slots). Smiths switch from xp iron bodies to
   filling the book (iron today; steel/mithril after phase 3).
3. **Coal and mithril**: add coal and mithril sites to gen-fleet-sites.py (danger filter applies), Diggers mine them,
   the Quartermaster stocks them, smelters make steel and mithril bars. Smiths fill the book with steel/mithril pieces.
4. **Drops knowledge**: generate `drops.json`; pick group targets by expected value, bones and herbs per hour at our
   levels; check multiway and safety (danger caps).
5. **Field quartermaster + chat supply**: the role above, on the desk engine and the chat market; kill-rate measured.
6. **Group fighting**: a group of N Steels + 1 field QM at a target: shared target selection (spread over npcs, or
   focus in multi), eat/retreat rules, death recovery (gear back via the book).
7. **Prayer flicking**: research (engine drain and protection timing; in progress), then a local-engine test harness
   (skill engine-local-boot): one bot vs one npc, prayer points and damage over N ticks — flicked vs always-on vs off.
   Ship only once flicking is measured to save points without letting hits through (tick-perfect skill).
