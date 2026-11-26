# 12: A second rune crafter with its own ferry line

User, 2026-11-26: "We should look to start training up a second rune crafter." Then: "The new runecrafter needs its own
runners. And half of the essence needs to go to it." And: "We can create new accounts for this cause." Code:
`bots/crates/swarm/src/crafter2.rs` (Job::Crafter2, Job::Feeder) in the swarm-rc pod.

**Who.** Only Runelord has Runecraft xp (hiscore type 21: one row), so every RC account is level 1. Crafter 2 is
**Quartz**, an online Miner (an air talisman, coins). The control key is `"crafter2": "Quartz"`. Its **Feeders are new
accounts**: `runners` is raised, and each fresh Runner that finishes Rune Mysteries with an air talisman becomes a Feeder
while the line is short of its target. Runelord's line runs on body, so his ferries are untouched: 35 BankFerries, his desk
and his login order. The crafter-2 desk is `swarm::desk` (order-agnostic), so new accounts logging in after Runelord cost
neither line a tick.

**Path (rev 274, `runecraft.dbrow`; xp per essence = `experience` / 10).** Air 1 (5 xp), earth 9 (6.5; talismans only in
Steels' banks), body 20 (7.5; every feeder would need a body talisman), **nature 44 (9)**, law 54 (9.5). The line stays
on **air from 1 to 44**: 55,649 xp = 11.1k essence, and the quest's talisman is the only one any Feeder needs. 44 → 54 on
nature takes 10.6k essence.

**The split (explicit; status `split`, the CRAFTER2 line).**
- Miners mine ~41k/h. Runelord uses ~20.5k/h (750 trades/h × 27). The surplus of ~20.5k/h, plus 3.37M banked notes, sits
  with the couriers.
- Feeders target = `crafter2_share` (default 0.5) × (mined − Runelord's use) / 680 ess/h per Feeder, capped by
  `crafter2_feeders_max` (default 15). Today that is 15 Feeders, ~10k essence/h, ≈ 51k air xp/h at 25 per trade.
- A Feeder banks its own stock. With an empty bank it holds the miners' desk at Edgeville for one trade, and the courier
  deals it 8,100 notes (≈ 12 h of trips), banked there (bank-to-bank), then 25 per trip at Falador east.
- No Feeder takes notes while the couriers hold < 1.7M (half of the banked stock). Runelord's ferries keep their 270-note
  chunks first (courier > 20k).
- Status fields: `mined_h`, `runelord_ess_h`, `surplus_h`, `crafter2_ess_h`, `feeders` / `feeders_online` /
  `feeders_target`, `courier_notes`.

**Crafter 2** stands on the Air Altar's approach tile and owns the desk. It crafts each load the frame it lands, and
banks its runes every 5,000 at Falador east. Safety: it portals out when hurt or poisoned, flees attackers, and carries
one banana (Wydin's; a failed buy waives it 30 min). With no Feeder online it crafts solo from its own bank (it holds
~56k essence from the first desk trades). A load is exactly 25, offered by count. Crafter 2 keeps only its talisman, one food and its runes, and drops anything else in the altar. A Feeder carrying 27 trades 25 and banks the 2 left over.

**Projection.** Air with the full line: 55,649 xp at ~45-50k xp/h ≈ **1.2 h** once 15 Feeders run. The Feeders' own Rune
Mysteries and first notes trip come first (~20-30 min each, staggered by the login gate). Solo it was ~1.8k xp/h.

**Nature (2026-11-26, BACKLOG 9).** Crafter 2's tick moves the line to nature (`crafter2::line()`, kept in
`.tui/crafter2-line`) once it is Runecraft 44 and holds or banks a nature talisman, and back to air if the talisman is
gone. Rev 274 has no tiara: everyone entering the ruins needs a talisman, and the 5 we hold are the Steels' (swarm pod).
- **Site** (`site::NATURE`): ruins 2460 (2868,3018), temple arrival (2400,4835), altar 2486 (2399,4840), exit portal 2473
  (2400,4834) → (2865,3022). Crafter 2 stands on (2400,4839). Bank: **Ardougne south** (2655,3283), with the 30-coin
  Ardougne ⇄ Brimhaven boat. That's 105 s each way at full energy; the boat is already in web walking, so no regen.
- **Ferry pattern** on swarm::desk: the first two Feeders holding a nature talisman are **Ferries**. Each owns a desk
  (`c2ferry0/1`) on the portal landing, takes a hauler's 25, goes in, gives them at `crafter2_nature`, and portals back
  out onto the same tile. The other Feeders are **haulers**: Ardougne → 25 essence + one round trip's fare (60; the rest stays banked)
  → the landing → their Ferry (name-hashed) → back. A hauler without a fare waits at the bank.
- **Crafter 2** keeps its fare coins too, and banks its runes at 2,000 (the jungle walk risks the stack).
- **Talismans and coins cross by `handover.rs`.** The control key `handover` holds the same list in both pods. A giver
  walks to the bank, withdraws, and requests the receiver once it's in view. The receiver answers the request once.
  Finished entries are kept in `.tui/handover.json`. Crafter 2's 17k coins go to the Feeders the same way (1,000 each).
- **Shilo Village** (user idea): its bank is ~60 s from the ruins with no fare. But the village gate needs Shilo Village
  complete (Jungle Potion first, Agility 32 for the crack, Nazastarool at 68-93, chisel Crafting 9). Every hauler banks,
  so every hauler would need it, and they are level-3 accounts. Not for Feeders; possible later for a Steel-crew line.

**Next** (docs/BACKLOG.md): the nature site at 44 (Karamja: ruins, bank, boat) with the Feeders moving over; the Steels'
nature talismans gathered to one collector, then to crafter 2 and its Feeders; law at 54 via Entrana (no weapons or armour).
