# Instructions (loaded every run; the user's standing wishes)

- Priority: Runelord (the crafter) keeps crafting. RC xp/h is the guiding metric (~85-95k/h when healthy, level 76
  on 2026-11-15). Then the essence supply chain (miners → Varrock courier → Falador courier → bank ferries).
- The Steel combat family (20 bots) trains melee: `duel_mode` "duel" (Duel Arena) or "guards" (pack of 20 on the NW
  Falador multi-combat guards, banking body talismans at Falador west). Deaths are fine; they walk back.
- Deploy only with `scripts/rcarmy.sh reload`. Don't interrupt Runelord mid-recovery.
- Consistency over tick-perfectness: first try fast, fallbacks slow and guarded.
- Report outcomes, not activity. Quiet when healthy.
- Random-event teleports: bots recover by themselves (docs/RECOVERY.md; log lines `RECOVER start/ok/HELP`). A
  `RECOVER HELP` (e.g. stuck on Karamja without the 30-coin fare) needs a decision: tell the user. Runelord teleported
  is always worth telling the user (he walks home carrying his runes; Kandarin spots cross White Wolf Mountain).
