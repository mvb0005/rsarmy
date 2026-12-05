# The dev host process and measuring xp/h honestly

Moved verbatim from SKILL.md. Read before quoting xp/h or running the host process.

## The host process (dev only, with both swarm pods scaled to 0)
`scripts/rcarmy.sh start|status|reload|stop`. `reload` hot-reloads in place: it snapshots the sessions and re-execs the
rebuilt binary with the sockets kept open (`--resume`). The pods reuse that snapshot code for their keeper handover.

## Measure xp/h honestly
Use `xph_60m` from a window with **no restarts**. Restarts dip the 10-minute rate for ~5 min. Quote it with the
runner count, trades/h (count `→ crafter` lines), declines, and tick ms. Baselines (2026-11-14): ~420 essence/h per
delivering runner (≈2.1k xp/h each at 5 xp/ess); a clean trade takes ≈2 s, so the crafter saturates around ~50 runners.
If the trade queue stays ≥ 3, the crafter (trade desk) is the bottleneck, so stop adding runners.
**xp/h tracks the BankFerry count** (2026-11-24): ferries fell 30 → 22 over two days and Runelord fell 140k → 107k with
slow "open" phases and an empty queue, which looked like a trade or login-order problem but was supply. Check the ferry count
first (`scripts/q sql` on snap, job='BankFerry', hourly) before tuning trades; ~640 ess/h per ferry. Ferries were lost when
a talisman rescue demoted the donor to Miner mid-trade (fixed 6fec269/4511fc9/9c11979).
**Ceiling check (2026-11-25):** back-to-back 8-tick trades = 750/h x 27 x 7.5 = 151.9k xp/h. Measure idle ticks by cause with
`bots/tools/rc-idle.py <events.jsonl> <t0> <t1> [-v]` (pairs each trade's TT, RATE and "→ crafter" lines; the docstring has the pod grep).
The 18:17-19:14 window (8.5% idle, 685 trades/h) broke down as: maze 3.6% (one 211-tick hole), mule hand-over failures plus one
stall 1.5% (the 48/54-tick holes were *not* random events), queue dry ("pick late") 1.65%, close 3t 0.83% (Tourmaline 21/21:
read after Runelord), open 6t with a ferry waiting 0.51%, craft late 0.42%. Fixed in acb388f:
- **Wrong login order costs no tick now:** the giver sends one blind confirm the frame after its accept, and the crafter batches
  accept + confirm when it first sees the offer; buttons on a screen that isn't open are dropped harmlessly (IfButtonHandler).
  TT shows `c.blindconf`/`g.blindconf`. So a giver logged in after Runelord no longer needs a relog (it couldn't fix it anyway).
- **The giver's request rides Runelord's bind anim (seq 791) in its own frames** (`giver_delay_over`, frame C+4), not 2.1 s after his
  xp think: that think ran 300-650 ms late at times. `g.wallclock` in a TT = the anim wasn't seen (fallback).
- **Mule hand-overs:** the crafter's `c.answer` fired in the frame between the two trade screens (his 4 s request guard had expired)
  and closed every rune hand-over 4-5 times + a desk reset, every ~2 h. `c.answer` in a TT always meant a broken cycle; it is
  window-gap guarded now. The giver re-accepts at once when the crafter's offer changes (`g.reaccept`).
- **Maze:** exact-route doors go on the frame we land past them, route steps chain within one think, the Old Man is not talked to
  again inside the maze. Runelord mazes ~0.1/h (13 in 134 h, the most of 131 bots; median bot 3), ~0.35% of ticks long-run.
- **Ferries:** body target = 2 per 3 done miners, capped at 35 (`body_ferry_target`). One per 2 held 32 with 63 miners while miners
  mined ~2x the crafter's use (`ess_flow`); talismans were never the gate (13 in one ferry's bank).
- **After (19:56-20:30, 34 min, 35 ferries):** 720 trades/h, 3.97% idle (was 8.5%), xph_60m 147k, tick 210 ms mean / 356 p95
  at 484 players. close 3t: 0 (was 0.83%); timing slips 0.88% + queue dry 0.62%; the rest (2.5%) was two loops where a ferry
  had just had a genie/old man event in the altar and every trade with it closed "we closed it" every ~4 s until benched (also
  seen ~1/h on 11-24/25). rcarmy now logs `event plan closes the trade: …` for the one unlogged close: read it next.
