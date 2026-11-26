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
1. **Gear knowledge** (DONE 2026-11-22: `bots/tools/gen-gear.py` → `bots/data/gear.json`, `swarm::gear::best_for`) (toolkit slice 2 shape): generate `gear.json` from content — every wearable: slot, wear levels,
   bonuses, and its sources (smith recipe, craft recipe, shop, drop). A fighter computes its best wearable per slot.
2. **Armour book** (DONE 2026-11-22: supply.rs book per slot; Smith route = a Smith claims the oldest order it can make and delivers it to the Steel that ordered it (since 2026-11-22; `supply_out:<name>` desks, no `supply_in`); shop route = the Buyer buys; equip on receipt for every slot, quest garments left alone): supply.rs v2 — a demand book for any ware (weapons + every armour slot), a stock at the Quartermaster,
   delivery by desk; the receiver equips (new: equip on receipt for all slots). Smiths switch from xp iron bodies to
   filling the book (iron today; steel/mithril after phase 3).
3. **Coal and mithril**: add coal and mithril sites to gen-fleet-sites.py (danger filter applies), Diggers mine them,
   the Quartermaster stocks them, smelters make steel and mithril bars. Smiths fill the book with steel/mithril pieces.
4. **Drops knowledge**: generate `drops.json`; pick group targets by expected value, bones and herbs per hour at our
   levels; check multiway and safety (danger caps).
5. **Field quartermaster + chat supply**: the role above, on the desk engine and the chat market; kill-rate measured.
6. **Group fighting**: a group of N Steels + 1 field QM at a target: shared target selection (spread over npcs, or
   focus in multi), eat/retreat rules, death recovery (gear back via the book).
7. **Prayer flicking** (BUILT 2026-11-25, docs/PRAYER.md): research (engine drain and protection timing), then a local-engine test harness
   (skill engine-local-boot): one bot vs one npc, prayer points and damage over N ticks — flicked vs always-on vs off.
   Ship only once flicking is measured to save points without letting hits through (tick-perfect skill).

## Prayer flicking: research (2026-11-22, from content/engine source; not yet measured)
**Superseded 2026-11-25 by `docs/PRAYER.md` (built, `duel::flick_frame`).** Each toggle runs `p_clearpendingaction`, so it
must re-send the attack. The 1-tick pattern below is replaced by an off+on re-arm every 4 frames, which keeps the prayer up
the whole fight for 0 points.
- **Drain** is a 5-tick player timer (`skill_prayer/scripts/prayer.rs2` ~30-50, 163-181): activating starts it if not
  running, deactivating the last prayer clears it. A protect prayer costs ~1 point per 5 ticks always-on; **on for < 5
  ticks then off costs 0** (the timer never fires). Resistance = 60 + 2 × prayer bonus (`player/scripts/equip.rs2:156`).
- **Protection is decided at the npc's attack tick** (`npc_combat_melee.rs2` ~34-50: `check_protect_prayer` reads
  `%prayer14` before `queue(combat_damage_player)`; magic/ranged the same). Off after the attack tick is free.
- **Toggle**: IF_BUTTON on `prayer:prayer_protectfrommelee` runs in `processClientsIn`, before `processNpcs`
  (`World.ts` ~340-404). A press sent after frame T-1 is live for the npc's attack at T.
- **Timing**: npc hits are exactly `attackrate` ticks apart (`%npc_action_delay`), but the attack anim and the hit are the
  same tick — no warning. The bot learns the phase from the first anim/hitsplat and predicts T + k·attackrate; flinch
  (attackrate/2), range loss and retargets break the phase → resync on every observed anim. Needs a per-npc attackrate
  table (npc configs; add to the generated npc data, doc 10 phase 4).
- **Pattern**: 1-tick flick (on for the hit tick, off the next) blocks every hit for 0 points; a lazy flick (≤ 4 ticks on)
  tolerates phase error at the same 0 cost.
- **Blocker**: protect from melee needs **Prayer 43** (missiles 40, magic 37); the Steels are at **Prayer 15**. Train
  Prayer first (big bones from hill giants: the phase-4 first target doubles as Prayer training).
- **Test** (skill engine-local-boot): one bot, prayer ≥ 43, one melee npc with a known attackrate; 100 ticks each of off /
  always-on / 1-tick / lazy; log prayer points, damage, each IF_BUTTON send tick and each `%prayer14` flip tick. Expect
  always-on ≈ 20 points, flicks 0 points and 0 damage. Also check the drain division by raw resistance (`prayer.rs2`
  ~172) on a fresh account.

## Best in slot (bots/tools/bis.py, 2026-11-22; tools only, no swarm change)
`bis.py --tables | --bracket A S D | --accounts [--json] | --plan [--json]` scores every wearable in `gear.json` per style
(melee-str, melee-tank, melee-acc, ranged, magic; formulas in the script header; melee weapons scaled by 5/attack speed),
keeps items with a source (smith, craft, shop with stock > 0: stock 0 means "only after a player sells it"), and ranks them per
slot and level bracket. Live: worn gear and quests from `swarm.sh state`, levels from the hiscore table.

**Steels' bracket (Attack 49, Strength 45, Defence 30, no quests; the Smiths' Smithing is 72, Diggers mine iron/copper/tin only):**

| slot | melee-str | melee-tank |
|---|---|---|
| head | Adamant full helm (shop 3520gp Helmet Shop) | same |
| cape | Fremennik cloak (shop 325gp, Rellekka) | same |
| weapon | Adamant battleaxe (shop 4160gp) | Adamant longsword (shop 3200gp Varrock) |
| body | Adamant chainbody (shop 4800gp Wayne's) | same |
| shield | Iron kiteshield (smith L27, 3 iron bars) | same |
| legs | Adamant plateskirt (shop 6400gp Ranael's) | same |
| hands | Leather vambraces (shop 18gp) | same |
| feet | Fremennik boots (shop 650gp, Rellekka) | same |
No neck, ring or ammo: the amulet of strength is stock 0 in Davon's shop. Per account the BIS follows its own Defence (Ada, D38,
gets adamant; Bo D27 and Cy D18 get mithril and steel).

**Acquisition plan (20 Steels, `--plan`, 155 pieces):** 54 iron bars (17 iron kiteshields, 1 plateskirt) from our own Smiths;
**338,470 gp** of shop goods: adamant helm x12 50.5k, battleaxe x20 83.2k, chainbody x12 57.6k, plateskirt x12 93.6k (+ mithril/black
filler), cloaks and boots 19.5k, vambraces 360, mithril/black platebodies 33.7k. The treasury (8.76M) covers it ten times over; **the
shops' restock does not**: every adamant piece is stock 1 with +1 per 9000-15000 ticks, so filling 12-20 pieces takes 16 h (chainbody),
22 h (helm), 24 h (plateskirt), 48 h (battleaxe). Next tier, not obtainable today: 51 rune bars (scimitars L90 x20, helm, chain,
kite, skirt), 88 adamant bars (platebody L88 x11, kiteshield L82 x11), 15 mithril bars (kiteshield L62 x5).

**Top 3 blockers:**
1. **No coal, mithril, adamant or rune ore.** Steel and up shields, adamant platebodies/kiteshields and every rune piece are
   unsmeltable; all 20 Steels settle for an iron kiteshield and shop-restock-bound adamant. Unblocking = phase 3 (coal + mithril sites).
2. **Smithing 72 vs 82-99.** Even with ore, adamant body/kite need 88/82 and rune scimitar 90 (rune helm 92, body 96-99): the
   Smiths' xp, not the Steels', gates the weapon, the biggest score slot (rune scimitar x20 = 40 bars).
3. **Quest gates:** Dragon Slayer (rune platebody, Defence 40; only 1 Steel is near D40, the quest is not in the quester), Regicide
   (rune halberd 83.2k at Port Tyras and the dragon halberd), Fremennik/viking (berserker helm). None of the 20 Steels has any of them.
