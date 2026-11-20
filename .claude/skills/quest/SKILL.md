---
name: quest
description: Add, fix and ship quests in the generic quester (bots/crates/swarm/src/quest/, the Steels' quest role in rcarmy). Covers the spec shape, the Do primitives, ship-then-verify (the fix ledger bots/tools/quest-fixes.py, checked by a cheap watchdog), triage of live STUCK reports with bots/tools/quest-stuck.py, the failure catalog, and the quester / quest-watchdog / quest-debug agent loop. Use it whenever the user says "add quest X", "implement a quest", "why is <Steel> stuck on <quest>", "quest STUCK", "the Steels are idle", "fix the quester", "make every Steel do every quest", or before spawning any quest agent (use the `quester` / `quest-watchdog` / `quest-debug` agents, never forks).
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

## Validation: assume it works, the watchdog checks
Questers and debuggers **don't validate live.** A change ships once its unit tests pass, with a ledger entry saying
what should change. A cheap watchdog then checks every entry against what the Steels actually do, and a cheap
debugger takes any miss. Live validation inside the quester was most of the 2.1 G tokens: 90–170 calls per fix,
mostly waiting and re-reading (2026-11-18/19).
```
bots/tools/quest-fixes.py add --quest <id> --sha <sha> --class <class> --expect "<checkable>" --by <agent>   # at ship
bots/tools/quest-fixes.py check            # CONFIRMED / REGRESSED (+ debug brief) / PENDING / STALE per open fix
bots/tools/quest-fixes.py close <sha> --verdict confirmed|regressed|superseded
```
- Verdicts: **REGRESSED** = a same-quest, same-class STUCK after the ship (+10 min for the reload); **CONFIRMED** = a
  `<id> COMPLETE` since and no such STUCK; **PENDING** = no Steel got there yet; **STALE** after 24 h.
- `--class` is the failures.md class (`new` for a new quest or an instrumentation line). `--expect` must be
  checkable from the logs: "no <class> STUCKs at stage N", "<id> COMPLETE".
- Still allowed before shipping, because they cost seconds: unit tests, `questbot --probe` (stage read and next
  step), and `bots/target/release/webwalk route L,X,Z L,X,Z --hp 38 --combat 33 --coins 300` for a risky leg.
- Local full runs (`questbot` with or without `--teleport`, on the local world from the `engine-local-boot` skill,
  ports 53594 / 18888, Steel stats via `--cheats "setstat attack 36|setstat strength 37|setstat hitpoints 38|give coins 300"`)
  are for a human, or a quester whose brief explicitly asks for one. A teleport pass isn't an on-foot pass (Waterfall,
  Cook and Demon Slayer passed teleport and failed on foot).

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
1. Unit tests pass (and `--probe` reads the stage right, for a new quest).
2. In `/home/mvb/rsarmy`: `git branch --show-current` (main), `git status --short` (a reload ships everyone's
   uncommitted code), `git pull --ff-only`, `git merge <branch>`, `git push`.
3. If the change touched `gen-webwalk.mts` or the renderer (`GEN_VERSION`, `RENDER_VERSION`), run
   `scripts/gen-webwalk.sh` first and tell the webwalk session.
4. `scripts/rcarmy.sh reload`. Success signal: `hot reload: resumed N sessions`.
5. Record it in the ledger (`quest-fixes.py add`) and stop. The watchdog verifies.

## Agents and the loop (use these, never forks)
| Agent | Model | Does |
|---|---|---|
| `quester` | opus | one new quest or one fix: spec, unit tests, ship, ledger. No live validation |
| `quest-watchdog` | haiku, read-only | `quest-fixes.py check` + `quest-stuck.py` + deaths + stuck bots → at most 5 debug briefs |
| `quest-debug` | sonnet | one brief: a small fix, or one diagnostic log line, shipped with a ledger entry; else a handoff diagnosis for a quester |

Subagents can't spawn subagents, so **the orchestrating session runs the loop:** `/loop 30m` → spawn
`quest-watchdog` → for each BRIEF spawn `quest-debug` (at most 3 at once) → for each handoff spawn a `quester`.
Between passes the orchestrator spawns questers for new quests. Each agent gets a few-line brief and starts at
about 50k tokens. A fork starts with the parent's whole context (median 517k; 50 forks re-read 2.1 G tokens,
2026-11-18/19).

## Pitfalls (dated)
- The bank-first rule of one quest banked another quest's key and disguise. Every quest withdraws its own
  `keep_items` (2026-11-19).
- A journal line shared by two stages made Goblin Diplomacy read stage 3 as 5 (2026-11-19).
- Glarial's tomb refuses carried weapons, armour and runes: bank them on the way in (Waterfall, 2026-11-19).
- A ship deck after a relog mid-voyage needs the gangplank (`recovery::DECK_PLANKS`, 2026-11-19).
