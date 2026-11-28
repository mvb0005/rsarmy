# Stewards, tolls v2, and the RP loop

Status (2026-11-28): design, from the user's answers on the day. It builds on the audit (docs/AUDIT-2026-11-28.md
§4 steps 3–4), docs/factions/WORKS.md (tolls v1, which this replaces), and the lore engine (`swarm::scene`, council.py,
architect.py, the Muster Board).

## The user's rulings (2026-11-28)
- **A project manager decides where resources go:** each house gets an in-world **steward** character, and a
  deterministic **planner** makes the calls. The steward announces them in character on the Muster Board. Claude
  reviews the priorities about once a day.
- **Toll size:** "a mix of high amounts of what we can produce a lot of but still low amounts of things that are
  harder to get."
- **Unique items:** "things like rare drops or high level gear. Like progression could be locked behind one rune bar
  or one rune ore."
- **RP:** Muster Board threads, in-game scenes, and "we need to record videos of the in game scenes for content."

## Tolls v2
Each Work's aspects get a `kind`:

| kind | what | size rule | example |
|---|---|---|---|
| `bulk` | something the house mass-produces today or nearly | owner ≈ 6 h of its **banked** rate; a fitting house ≈ 1–2 h | 8,000 steel bars, 3,000 swordfish |
| `stretch` | common once a new capability exists | ≈ 2 h of the expected rate once built: hundreds to low thousands | 1,000 yew logs, 2,000 fire runes |
| `keystone` | rare drops or high-level gear | **1–5 items** | 1 runite bar, 5 magic logs, 3 dragon bones |

- **The keystones are the real gate.** A Work opens to its build only when every keystone is in. Bulk and stretch
  fill the stage posts (25/50/75%).
- `paid` weights a keystone so the posts read honestly: the keystones together are worth 40% of a Work, bulk and
  stretch share the rest by aspect. A Work can't pass 60% until a keystone lands.
- **Stock banked before the toll counts** for bulk. That's the point of bulk: the houses earned it. The stretch rule
  lives in the stretch and keystone rows.
- **Small design calls, decided:**
  - each aspect states its basis in `note` (rate, level gate, site);
  - every keystone names its source (rocks or monster, levels, quest) and the house's current best level;
  - a keystone must be obtainable on our map today, or by work already on the roadmap.

### Candidate keystones (the tolls agent verifies each against content and live levels)
| Work (owner) | owner's keystone | why it's a stretch today |
|---|---|---|
| Blast Furnace (Charter) | **1 runite bar** | Smithing 85: the Charter's best is 84. Runite ore needs Mining 85 (best 77) at the Wilderness rocks. |
| Farming (Greenwardens) | **5 magic logs** + **1 magic longbow** | Woodcutting 75 at 13 magic-tree placements; no Warden cuts or banks above willow today. Fletching 85. |
| Slayer (Iron Oath) | **3 dragon bones** | Green dragons in the Wilderness; anti-dragon shield or antifire potion; the Steels don't fight dragons today. |
| The Abyss (Ninth Altar) | **25 law runes** + **25 cosmic runes** | Entrana with no gear, plus Troll Stronghold talismans; Lost City and Zanaris. |
| Castle Wars (all houses) | one each: **1 runite ore** (Charter), **1 yew longbow** (Wardens), **1 rune scimitar** (Oath; a drop, the Champions' shop or a smith), **100 death runes, or a Wilderness-altar first** (Altar; verify) | Each is the house's first item of its tier. |

## The stewards
- **One steward a house:** a bot account chosen from the house's members (≤ 12 characters, an RP name). It stands
  at the house's bank as a desk when receiving, and its Bot carries `rsarmy.dev/role: steward`.
- **The planner** (`bots/tools/steward.py plan|run`, in-cluster cron like works-sync) runs every 10 min for each house:
  1. Reads its house's Works (owed, by kind), banked stock across members (Bot status), the measured rates
     (`JOBRATE` once audit F10 lands; xph.py until then), and the house's own needs: supply desks, kits, quest
     supplies (questsupply.rs), pantry.
  2. Allocates by fixed rules:
     - first keep the house running (food, tools, desks);
     - then **reserve** what's owed to open Works, so the house's own consumers can't spend it (audit F3);
     - then consolidate the stock bank to bank to the steward (`stock.rs` notes);
     - then `deliver` from the steward to the Architect (control key, capped, unique tags; audit F2);
     - surplus goes back to progression.
     - **Capability gaps** (a stretch or keystone item no member can make) become **requests**: a job change for N
       bots, a training goal, or a trade ask to another house.
  3. Writes its decisions to the swarm control files (reserve, deliver, job targets) and to one JSON record per run
     (`.tui/steward-<house>.json`). Claude can audit it, and the post-writer reads it.
- **Inter-house asks:** a house that lacks an input (bowstrings, talismans, bones) posts an ask. The house that makes
  it answers with a trade through the couriers. The planner on both sides sees the ask as a demand row.
- **The RP layer.** Each steward posts in character on the Muster Board:
  - its orders when they change: "Twelve hands to the yews at Edgeville";
  - each delivery to the Architect;
  - asks to other houses.
  Leaders answer in council (council.py, architect.py `consult`). The posts are written by Claude, not by a local LLM
  (the Chronicler is off), from the planner's JSON record, in the canon (LORE.md + Faction specs).
- **Daily review:** Claude reads the stewards' records and the Works. It changes priorities through a small
  `steward` spec on each Faction (weights, banned jobs, focus), never by hand-editing control files.

## Scenes and video
- **Milestones are scenes:**
  - a keystone delivered (the steward hands it to the Architect with the house watching);
  - a Work's stages at 25/50/75/100%;
  - a feature unlocked (a ribbon-cutting at the site);
  - councils.
  Scripts go through the existing validator (whole sentences, 80 characters or fewer, canon names) and run on
  `swarm::scene` across the pods.
- **Recording** (`bots/tools/record.py` or a `recorder` pod):
  - A camera account (staff ≥ 2, not on any roster) logs into the webclient (`/rs2.cgi`) in headless Chromium
    (Playwright).
  - It uses `::spectate <cast member>`, or stands at the scene's mark, and records the scene from `gather_at` to
    `end_at` plus a margin, at 1280×720.
  - The output is MP4 (H.264) in a host directory outside git (`~/rsarmy-videos/<date>-<scene-id>.mp4`), with a
    sidecar JSON holding the script, cast and Work.
  - It triggers itself from the scene entries in the control files. No hand-starting.
  - It is checked against the client API freeze: it uses only the real webclient, and no server change beyond the
    existing `::spectate`.
- The first exit: council-2, or the first keystone hand-off, recorded end to end, with the file playable and the
  lines legible.

## Build order
1. **Delivery plumbing** (audit F1, F3, F4, F6, F7, giver full-pack): the fleet delivery hook, reserves, the bones
   moved to an Oath account, a durable tally.
2. **Tolls v2** (schema `kind`, the keystone gate and weighting in works.py sync, the CRD, works.yaml re-sized from
   banked rates) and **the steward planner**, with Muster Board posts.
3. **The recorder**, plus the scene hooks on milestones.
4. **Capability for the stretch and keystone rows**, slice by slice, on the toolkit (audit §4 step 6). Each row the
   steward reports as a gap is a candidate.
