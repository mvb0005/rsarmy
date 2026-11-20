---
name: quest
description: Add, fix, test and ship quests in the generic quester (bots/crates/swarm/src/quest/, the Steels' quest role in rcarmy). Covers the spec shape, the Do primitives, the test ladder (unit → questbot teleport → questbot on foot with Steel stats → live), triage of live STUCK reports with bots/tools/quest-stuck.py, the failure catalog, and shipping. Use it whenever the user says "add quest X", "implement a quest", "why is <Steel> stuck on <quest>", "quest STUCK", "the Steels are idle", "fix the quester", "make every Steel do every quest", or before spawning any quest agent (use the `quester` / `quest-watch` agents, not forks).
---

# Quests: add, fix, test, ship

The quester runs any quest as data: `fn(stage, &World) -> Do`. The stage comes from the quest list colour plus the
journal text (the progress varps are server-only), and is re-read before every step, so the spec holds no state.
Read the header of `bots/crates/swarm/src/quest/mod.rs` once; it explains stage detection, `Do`, and `go()`.

**Before debugging anything, read `failures.md` (next to this file).** 907 live STUCKs and 50 agent reports fall
into ten classes, and most new failures are a known class at a new spot.

## Where things live
| What | Where |
|---|---|
| Spec per quest (smallest example: `romeojuliet.rs`, 58 lines) | `quest/<id>.rs` |
| `Do` primitives (~40: Talk, Take, OpLoc*, Chain/Link, Kill, Withdraw(N), MakeRoom, TalkUntil, …), `Done`, `keep_items`, `QUESTS`, `missing()` | `quest/mod.rs` |
| Rotation `ORDER`, stage cap `MAX_STAGE` (45 min), repeat guard, escapes, STUCK reports | `quest/role.rs` |
| Food, eating, flee, fight floors (`need`, `gate`) | `quest/survive.rs` |
| Nearest-bank trips | `quest/bank.rs` |
| Journal fragments per stage, npc spawns (generated) | `bots/data/quests.json`, `docs/guides/quests/<id>.md` (`bots/tools/gen-guides.py`) |
| The quest's own content (truth for every id, tile and message) | `server/content/scripts/quests/` (`quest_<x>/`) |
| Live STUCK reports (one JSON line each) | `.tui/quest-stuck.jsonl` |

## Add a quest
1. **Read the guide and the content script**, not the wiki: `docs/guides/quests/<id>.md`, then the `.rs2` files
   it names. Note per stage: who to talk to, the dialogue choices, the items, the locs, and the exact messages.
   Look for hidden state the bot can't see (per-player varps such as the mill, levers, a random killer) and plan
   to infer it from messages.
2. **Write `quest/<id>.rs`** in the `romeojuliet.rs` shape: constants with their source, a `step` match on stage
   and inventory, and every "lost the item" branch (re-get it, don't fail). Reuse existing `Do` variants. Add a new
   one only when none fits, mark it `// added for <id>`, and give it a unit test.
3. **Register it:** `QUESTS` and `keep_items` in `mod.rs`, append to `ORDER` in `role.rs`, and add requirements to
   `missing()` and the food per stage to `survive::need` if it fights or tanks.
4. **Unit tests:** steps per stage, plus the test that every stage's journal reads as itself.
   `cd bots && cargo test --release -p swarm --lib`.

## Test ladder (each rung must pass before the next)
The local world comes from the `engine-local-boot` skill (ports 53594 / 18888). Never run cheats against the
cluster: questbot refuses port 43594.
```
B=bots/target/release/questbot   # cargo build --release -p swarm first
$B --port 53594 --web-port 18888 --user q<id>1 --quest <id> --probe         # stage + next step, then log out
$B --port 53594 --web-port 18888 --user q<id>1 --quest <id> --teleport \
   --cheats "setstat attack 36|setstat strength 37|setstat hitpoints 38|give coins 300"   # logic only
$B --port 53594 --web-port 18888 --user q<id>2 --quest <id> \
   --cheats "setstat attack 36|setstat strength 37|setstat hitpoints 38|give coins 300"   # ON FOOT: the real test
```
- `--teleport` needs staff level ≥ 2 on the local db: `python3 -c "import sqlite3;c=sqlite3.connect('server/engine/db.sqlite');c.execute(\"UPDATE account SET staffmodlevel=2 WHERE username='q<id>1'\");c.commit()"`.
- Success signal: `q<id>2: <id> COMPLETE (<s> s)`. **A teleport pass is not done:** Waterfall, Cook and Demon Slayer
  passed teleport and then failed on foot.
- Steel stats (attack 36, strength 37, hp 38, ~300 coins, no item cheats) or it isn't a Steel test. A fresh 10-hp
  account died 249 times at the goblin village.
- Many accounts: `scripts/questbot-batch.sh --quest <id> --users a,b --jobs 2`.
- Price risky legs offline first: `bots/target/release/webwalk route L,X,Z L,X,Z --hp 38 --combat 33 --coins 300`.

## Triage live STUCKs (rcarmy, the 20 Steels)
```
bots/tools/quest-stuck.py --since 60                    # by class, by quest, top groups with the newest example
bots/tools/quest-stuck.py --quest prince --examples 3   # one quest
```
Then match the class in `failures.md`. Confirm with one targeted grep, cut and tailed:
`grep -a "<Bot> Steel: " .tui/rcarmy.log | tail -40 | cut -c1-250`. If two reads don't explain it, **add a log line
and ship that** instead of reading more code: one diagnostic line found the supply-trade bug in one cycle after an
hour of theorising (2026-11-19).

## Ship
Work in a worktree on its own branch (the shared checkout is used by other sessions).
1. Unit tests pass, and the on-foot rung passed (or say plainly what wasn't run live).
2. In `/home/mvb/rsarmy`: `git branch --show-current` (main), `git status --short` (a reload ships everyone's
   uncommitted code), `git pull --ff-only`, `git merge <branch>`, `git push`.
3. If the change touched `gen-webwalk.mts` or the renderer (`GEN_VERSION`, `RENDER_VERSION`), run
   `scripts/gen-webwalk.sh` first and tell the webwalk session.
4. `scripts/rcarmy.sh reload`. Success signal: `hot reload: resumed N sessions`.
5. Verify within minutes: `bots/tools/quest-stuck.py --since 15 --quest <id>`, and grep for `<id> COMPLETE`.
   Never reload while another agent's live check is mid-run: ask first.

## Agents (use these, not forks)
- `quester` (`.claude/agents/quester.md`): one quest, or one STUCK class, end to end. Brief: the quest id, the
  symptom with one example report line, the branch name.
- `quest-watch` (`.claude/agents/quest-watch.md`, cheaper model, read-only): watches the live Steels and reports
  new STUCK groups and deaths. It never edits.
- **At most 3 questers at once.** They share one live army, one log and one reload path. A fork inherits the
  parent's whole context: 50 forks re-read 2.1 G tokens on 2026-11-18/19, against about 50k per call for a fresh agent.

## Pitfalls (dated)
- The bank-first rule of one quest banked another quest's key and disguise. Every quest withdraws its own
  `keep_items` (2026-11-19).
- A journal line shared by two stages made Goblin Diplomacy read stage 3 as 5 (2026-11-19).
- Glarial's tomb refuses carried weapons, armour and runes: bank them on the way in (Waterfall, 2026-11-19).
- A ship deck after a relog mid-voyage needs the gangplank (`recovery::DECK_PLANKS`, 2026-11-19).
