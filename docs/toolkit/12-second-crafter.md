# 12: A second rune crafter (toward nature runes)

User, 2026-11-26: "We should look to start training up a second rune crafter." Code: `bots/crates/swarm/src/crafter2.rs`
(Job::Crafter2, control `"crafter2": "<name>"`), in the swarm-rc pod, on the RC army's bank, desk and spare-talisman code.

**Who.** Nobody but Runelord has Runecraft xp (hiscore type 21: one row), so every RC account is level 1. Crafter 2 is
**Quartz**, an online Miner: an air talisman and 252 essence in its bank, 17k coins. It needs no relog, takes no ferry,
and Runelord's login order is untouched. 81 → 80 miners still fills the ferry cap (2 per 3 miners = 53 > 35).

**Path (rev 274, `skill_runecraft/configs/runecraft.dbrow`; xp per essence = `experience` / 10).**
| altar | level | xp/ess | talisman we hold (RC pod) | essence for the stage |
|---|---|---|---|---|
| air (Falador) | 1 | 5 | every RC account's own bank | 1 → 20: 4,470 xp = **894** |
| earth | 9 | 6.5 | only Steels' banks (swarm pod): skipped | - |
| body (Edgeville) | 20 | 7.5 | ferries' spares (Oli Topaz 10, Wren Gypsum 10, Gwen Scoria 4, Ren Onyx 2) | 20 → 44: 51,179 xp = **6,824** |
| nature (Karamja) | 44 | 9 | 5 banked by Steels (swarm pod) | 44 → 54: 95,223 xp = 10,580 |
| law (Entrana) | 54 | 9.5 | Troll Stronghold (quest agent) | - |

So 1 → 44 takes **~7.7k essence**, 0.2% of the couriers' 3.37M surplus (+20k/h). Rates from the ferries' trips: air
~740 ess/h (3.7k xp/h) → **~1.2 h to 20**; body ~640 ess/h (4.8k xp/h) → **~10.7 h to 44**; ~12 h in all.

**Stage 1 (built).** The tier is the best altar with a talisman held (pack or bank) *and* the level: air, then body.
- Essence: its own bank. Empty, it holds the miners' desk at Edgeville for one trade, only while no ferry holds it and the
  courier there holds > 20k notes. The courier deals it `CHUNK` = 8,100 notes (offer-X; a ferry's chunk stays 270). It
  banks them on the spot, then withdraws 26 a trip at the tier's bank (bank-to-bank).
- At 20 without a body talisman it keeps crafting air and is the first spare-talisman taker (`army::spare_talisman_taker`):
  a ferry with a spare hands it one at the body ruins (Desk::Return), whether or not the ferries are short.
- Safety: one load at a time, runes banked every trip, flees attackers, portals out when hurt or poisoned. Food: one
  banana from Wydin's (Port Sarim); the RC group held no food at all. A failed buy waives it for 30 min.
- `CRAFTER2` line every 5 min: level, xp, xp/h (10-60 min window and run), essence used, tier, bank stock, hours to 20/44.

**End state.** Crafter 2 crafts **nature** at Karamja (its ruins on Karamja; 30 gp boat from Port Sarim) with its own
ferry line: miners are 2x over Runelord's use (41k/h mined vs 20.5k/h), so its ferries come from new talismans and
miners, never from Runelord's 35 (`body_ferry_target` unchanged). The Steels' nature talismans (~6/day from the
hobgoblin mine) go to one collector as notes, then to its ferries (body-runes-plan). Those stages are in docs/BACKLOG.md.
