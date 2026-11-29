# Slayer: Season 1 research spec (the Iron Oath)

> **RULING (user, 2026-11-27):** "slayer can mostly be based on what we have access to (but include wilderness slayer)."
> Season 1 = the subset below built on what rev 274 has, **plus Wilderness Slayer** (a Wilderness master and
> Wilderness tasks; the houses are Wilderness people). Missing models and NPCs may be **imported from a later cache**.
> Slayer counts toward the total level (a webclient change, no new packet).

## Season 1 scope (re-scoped by the owner, 2026-11-27)

This section **replaces section 3 ("Season 1 subset"), section 4's tier 1 master list, section 5's build plan, size
and exit criterion, and the open questions in section 6**, which the rulings closed (NPC spawn lines are allowed,
Slayer counts in the client's Total Lvl, later-cache imports are allowed). Sections 1 and 2 (the research and the rev
274 inventory) stand.

**Three masters: two in Edgeville, the Oath's seat, and Turael in Burthorpe** (Turael added by the second shift,
2026-11-27, as the faithful way out of a task; see "Turael" below).
- **Vannaka** (Edgeville Dungeon, 3146,9913, imported from rev 377 npc 1597): his real task table [V], filtered to
  monsters rev 274 spawns: hill giants, hobgoblins, ice warriors, ice giants, moss giants, ogres, lesser demons,
  trolls, fire giants (combat gates as [V]; amounts and weights current OSRS). Kalphite is off (no webwalk route into
  the lair). Combat 40 to get a task.
- **Krystilia, the Wilderness Slayer master** (Edgeville guardhouse, 3110,3512: the jail north-east of the bank) [KR].
  Rules as the real thing has them: kills count **only inside the Wilderness** (our `wilderness_zones` test at the
  npc's square), **no combat check**, refuses Slayer level 1, one task at a time across both masters, **her own task
  streak**, 25 points a task. Her release date per the wiki infobox is 11 July 2013 (OSRS; "Update:Patch Notes (11 July
  2013)"), so no RS2 cache has her: her appearance is a stand-in from existing kits (ours).

**Krystilia's list = her real table ∩ our Wilderness.** Every jm2 NPC spawn was tested against `wilderness_zones`
(surface x 2944–3391, z 3520–6399; underground z 9920–12799). Kept, with her amounts and weights [KR]: bandits (the
bandit camp), bears, black demons, black dragons (Dragon Slayer started), black knights, chaos druids, dark warriors,
earth warriors, fire giants, greater demons, green dragons (Dragon Slayer started), hill giants, ice giants, ice
warriors, lesser demons, magic axes (Thieving 23), moss giants, pirates (Thieving 39), rogues, scorpions, skeletons,
spiders, zombies (23 tasks). **Cut, because no such monster spawns in our Wilderness:** abyssal demons, ankou,
aviansies, bloodveld, dust devils, ents, hellhounds, jellies, lava dragons, mammoths, nechryael, revenants, spiritual
creatures, and the Wilderness bosses.

**Points and streaks [PT]: in.** Nothing for the first four tasks of a streak, then Vannaka 8 and Krystilia 25 per
task (Turael 0, but his count in the standard streak), x5/x15/x25/x35/x50 on every 10th/50th/100th/250th/1000th. A
normal streak and a Wilderness streak. **Cut:** blocking (not asked for), Slayer's enchantment, emblems, and
Krystilia's "go and see Aya" line (no Aya).

**Rewards (user rulings 2026-11-27: "add the 30 point skip and the reward shop too").** Each master's "Have you any
rewards for me, or anything to trade?" (Turael's transcript option [T]) leads to "Rewards." or the equipment shop.
Rev 377 has no Rewards interface (the points system is 2008 in RS2, 2013 in OSRS), so ours is a dialogue menu with the
points shown. Source [SR] https://oldschool.runescape.wiki/w/Slayer_Rewards (prices as listed there).
- **Cancel task, 30 points: in.** "Cancels the player's current assignment without penalties" [SR]: the streaks stay.
  Refused with no task or under 30 points. ([SR] lists the price as "30-100"; the user's ruling is the 30-point skip.)
- **Block: out** (not asked for).
- **Buy:** broad arrows x250, 35 points: **in** (imported rev 377 obj 4160 and its stack models; Ranged strength +28,
  magic bows or stronger, equip needs Slayer 55 and Ranged 50, untradeable [BA]
  https://oldschool.runescape.wiki/w/Broad_arrows; projectiles reuse mithril's, ours). Out: Slayer ring (75; not in
  rev 377, its teleports go to places we lack), broad bolts (35; not in rev 377), herb sack (750), rune pouch (750) and
  looting bag (10) (none in rev 377).
- **Extend: in** where the monster is on a Season 1 table (the new amounts apply to every master that assigns it [SR]):
  Fire & Darkness 50 (black dragons 40-60), It's Dark in Here 100 (black demons 200-250), Greater Challenge 100
  (greater demons 200-250). Out (the monster isn't on any Season 1 table): Need More Darkness, Ankou Very Much,
  Suq-a-nother One, Pedal to the Metals, Spiritual Fervour, Augment my Abbies, Bleed Me Dry, Smell Ya Later, Birds of a
  Feather, Horrorific, To Dust You Shall Return, Wyver-nother One/Two, Get Smashed, Nechs Please, Krack On, Get
  Scabaright on It, Basilonger, More at Stake, Revenenenenants, More eyes than sense, Un-restraining Order, Let's Stay
  All Aquanite, Can of Wyrms, Gryphon and on, I see Dragons.
- **Unlock: out**, each because what it unlocks isn't in our build: Gargoyle Smasher, Slug Salter, Reptile Freezer,
  'Shroom Sprayer (their monsters), Malevolent Masquerade (no Slayer helmet), Ring Bling (no Slayer ring), Broader
  Fletching (no broad arrowtips or bolts), Seeing Red, Watch the Birdie, Hot Stuff, Like a Boss, Reptile Got Ripped,
  Bigger and Badder, Duly Noted, Stop the Wyvern, Double Trouble, Basilocked, Actual Vampyre Slayer, I Wildy More
  Slayer, Warped Reality, Lured In, Wings Spread, Chance of Heavy Frost (their monsters or masters). **Task Storage
  (500): in** (coordinator ruling 2026-11-29): permanent; one stored task; Store needs a task and an empty slot, Unstore
  needs no current task, else it swaps; free; any master, Krystilia's too (27 Aug 2025) [SR]. Streaks untouched (ours: the
  wiki is silent). State `slayer_stored_task`/`slayer_stored_count` (varps 438-439), `slayer_unlocks` bit 3.
- State: `slayer_points` (existing), `slayer_unlocks` (varp 437, perm: the Extend bits).

**Larran's keys (user ruling 2026-11-27: "the key drops for now (we can add the chest later)"): keys in, chests out.**
[LK] https://oldschool.runescape.wiki/w/Larran%27s_key: dropped by monsters killed inside the Wilderness while on a
Krystilia task for them, at 1/(floor(3/10 x (80 - L)^2) + 100) for combat level L in (0,80], 1/(floor(-5/27 x L) + 115)
for (80,350], 1/50 above (the +20% for Slayer monsters and +15% in the Wilderness Slayer Cave don't apply: neither
exists here). Stackable, tradeable, 90 coins, weight 0, Drop only, examine "Opens Larran's chests in the Wilderness."
A ground drop to the killer, rolled in `~slayer_npc_death` (no drop table touched). The model is our `inv_key`
recoloured (ours: OSRS-only item). **Always lost on death** [LK]: built (coordinator ruling 2026-11-29): a new obj param `death_never_kept`
keeps it out of the kept items in `death.rs2` (`~move_priciest_item_on_hero_to_death`, PvE and PvP); it drops as unkept
items do. **Shared-file change:** abyss-pouches and castle-wars also edit `death.rs2`. No
Larran's chests, so the key has no use yet. Test cheat: `%slayer_key_test` (varp 436, temp) = 1 forces 1 in 1.
Turael's reassignment is in Season 1 (below); the points-based skip and block stay out (an open question with the user).

**Words.** Verbatim from the transcripts: Vannaka's "Excellent, you're doing great. Your new task is to kill N X.",
"You're still hunting X; you have N to go. Come back when you've finished your task.", "Good luck! Don't forget to
come back when you need a new assignment."; Krystilia's "Yeah? What do you want?", her four-line Wilderness warning,
"Yes, I understand I must kill it in the Wilderness.", "You're still meant to be slaying X in the Wilderness; you have
N to go...", "You've already been assigned something." **Ours** (no transcript has them): Vannaka's greeting and
combat-40 refusal, Krystilia's Slayer-1 refusal wording (she sends players to Turael in Burthorpe, as the wiki says she does [KRW]), the tips,
the gem's Activate talk, the gem's Check line ("You're assigned to kill X[ in the Wilderness]; only N more to go."),
and the completion line ("You've completed N tasks[ and received P points, giving you a total of T]; return to a
Slayer master."), all after the later game's wording.

**Also built:** Slayer xp per kill = the npc's hitpoints [S], credited to the hero (`npc_findhero`, the drop owner);
the enchanted gem (imported rev 377 obj 4155, 1 coin, Activate and Check); the masters' Slayer Equipment shop (gem
only); the skill-tab cell, level-up and a two-page skill guide (Masters, Equipment). State is server-side varps
(`slayer_task`, `slayer_count`, `slayer_streak`, `slayer_wild_streak`, `slayer_points`, `slayer_tasks_done`), never
transmitted.

**Turael [T][U2][PT][KRW]** (Burthorpe, in his house south of the general store: 2929-2934,3534-3539 in our rev 274
square m45_55, door `loc_1530` at 2929,3536; he stands at 2931,3536; imported from rev 377 npc 70; the spawn line is ours).
- **No requirement** to get a task ("There are no level requirements to receive Slayer tasks from him" [T]); his
  tasks' combat gates apply as the others' do. His tasks give **0 points but count in the standard streak** [PT].
- **The swap** [T][U2]: he replaces another master's task with one of his own, warning first ("Although, it's not an
  assignment that I'd normally give... I guess I could give you a new assignment, if you'd like." / "If you do get a
  new one, you will reset your standard task streak of N."), and on "Yes, please." resets that master's streak: the
  standard one for Vannaka's, **only the Wilderness one** for Krystilia's [PT]. He "will refuse to change his own
  tasks", and a task "that Turael could assign himself" can't be swapped [T]. Ours: "could assign himself" means
  his Season 1 table below, matched by task name (so Krystilia's skeletons, zombies, scorpions, spiders and bears stay);
  the wording of that refusal and of "Wilderness task streak" is ours.
- **His table = his real one [T] ∩ what rev 274 spawns and the bots can reach** (15 tasks, weight 103): bats, bears,
  birds, cows, dogs, dwarves, ghosts, goblins, monkeys, rats, scorpions, skeletons, spiders, wolves, zombies. **Cut:**
  banshees, cave bugs, cave crawlers, cave slimes, crawling hands, icefiends, lizards, minotaurs (no such npc in rev
  274), kalphite (no webwalk route into the lair), seabirds from birds (no Attack op).
- Krystilia's Slayer-1 refusal sends players to him [KRW]; the gem's Activate reaches him for his tasks.
- [T] https://oldschool.runescape.wiki/w/Turael and Transcript:Turael; [U2] Update:Ghosts Ahoy and Slayer Update;
  [PT] Slayer reward point; [KRW] https://oldschool.runescape.wiki/w/Krystilia (Slayer 1: "insisting that they first
  need to speak to the Burthorpe Slayer Master Turael").

**Pens (the bots' task sites, `bots/crates/swarm/src/slayer.rs` `PENS`/`PROVEN`).** Every pen was run end to end on
`tw-slayer` (2026-11-27) by a pinned probe: rcarmy's test-only `"slayer_probe"` sets the task (`::setvar`, 3 kills) and
the bot reads it from the gem, travels from wherever it is, and kills. Steel-stat accounts (60/60/55/60, prayer 43,
mithril scimitar; the third batch in adamant). Time = from reading the task to the completion message.

| task (master) | pen | 3 kills in | deaths | result |
|---|---|---|---|---|
| hill giants, hobgoblins (V); skeletons, zombies, scorpions (K) | farm's giants/hobgoblins, the low-Wilderness pens | first shift | 0 | proven (slayertest unattended run) |
| ogres (V) | 2494-2505,3087-3099 | 382 s | 0 | proven |
| moss giants (V) | 2547-2558,3399-3411 | 528 s | 0 | proven |
| ice giants (V) / (K) | frozen waste | 375 / 183 s | 0 | proven |
| ice warriors (K) | frozen waste | 355 s | 0 | proven |
| bandits, bears, black knights, chaos druids, dark warriors, hill giants, rogues, spiders (K) | Wilderness | 122, 130, 266, 227, 171, 311, 279, 57 s | 0 | proven (black knights' camp moved to 3030,3845: the old one had no path; chaos druids new, past the Edgeville Dungeon's gate) |
| Turael's 15: bats, bears, birds, cows, dogs, dwarves, ghosts, goblins, monkeys, rats, scorpions, skeletons, spiders, wolves, zombies | see `slayer.rs` (Karamja by boat for monkeys, East Ardougne for dogs) | 97, 203, 304, 179, 480, 198, 178, 79, 210, 76, 285, 54, 159, 352, 114 s | 0 | proven (cows: a zone inside the fence, fixed) |
| trolls (V) | Death Plateau | - | 3 (unarmoured), 2 (adamant) | **cut**: a Steel dies before 3 kills |
| ice warriors (V) / lesser demons (V) | frozen waste / Wilderness 3012-3019,3843-3854 | 1471 / 811 s | 0 | proven (slow: food trips on a test world) |
| lesser demons (K) / moss giants (K) | Wilderness | 1212 / 441 s | 0 | proven |

**Tasks no pen serves** (each goes to Turael, none is on his list, so `tests::every_task_has_a_way_out` holds): fire
giants (Krystilia's only spawn is the deep-Wilderness dungeon, route risk over the cap; Vannaka's Waterfall dungeon has
no route), earth warriors, magic axes, pirates, black dragons (no route: locked doors, the pirates' and axe huts, the
deep dungeon), black demons (level 172 in the Edgeville Dungeon: route risk 210), greater demons (no reachable
Wilderness spawn), green dragons (no anti-dragon shield), trolls (deadly, above).

**The bots' way out** (`slayer.rs`): a task with no proven pen, two deaths on it, or no route ("no safe path" / "no
path") goes to Turael for a swap, unless it is on his list; then the bot keeps it (deaths are fine) and the invariant
test guarantees it has a proven pen. **First, the 30-point skip**: with 30+ points (or points unknown: the Rewards menu
says) it cancels at the task's own master when that master is no nearer than Turael is far (tiles, ours; Vannaka counted
from the Edgeville Dungeon trapdoor), or when Turael won't take the task; the skip keeps the streak. Bots don't buy
from the shop. Steels pick up Larran's keys and bank them at once. Master choice: Turael under combat 40, Krystilia at Slayer 2+, combat 60+ and 50
hitpoints, else Vannaka (ours). Triage: `slayer-stuck` (4) and `slayer-unsafe` (2) in `bots/tools/triage.py`.

**Tiers (section 4) still stand**, with Krystilia and Turael added to Season 1 and the Slayer Tower and Mazchna as tier
2. Rev 377 has every master and Slayer monster (`docs/factions/CACHE-IMPORT.md`), so the tiers need no stand-ins.

**Size (re-estimated): 10 agent-days = 40 buildHours (unchanged).** Wilderness Slayer adds about 1.5 days (her table,
the census, the Wilderness rule, points); the importer saves the model work.

**Exit criterion (amended).** (1) `slayertest` passes on `tw-slayer` (41 checks, 2026-11-27): the refusals, an
assignment read from dialogue, the gem's Check and Activate, off-task 0 xp, on-task hp xp, completion, Krystilia's
assignment and her Wilderness-only rule, points from the 5th task of both streaks and the 10th's x5, Turael's swap and
refusals and the streak resets, Larran's key (on-task Wilderness only, stacking), the 30-point skip (refusals, streak
kept) and the reward shop (a purchase and a refusal, an Extend once). (1b) `slayer.rs`
`tests::every_task_has_a_way_out`: every task has a proven pen or Turael takes it.
(2) One Steel-stat test bot under rcarmy completes three different tasks back to back unattended on `tw-slayer`, one
of them Krystilia's. (3) The live hour on world-0 and the `scripts/ticks.sh 300` number are the orchestrator's, after
the deploy (tick is not a gate, ruling 8).

**Exit run 2026-11-29 (tw-slayer image e21e2591c0e1: content `slayer` cc6dea8bb, engine `slayer` 55833236 = rsarmy
4da6c7ca merged, webclient `stats-18-19` 332e7b2).** (1) `slayertest` 41/41 PASS (50 checks from 2026-11-29, with Task Storage and the key's loss on death: 49/50, the miss the
known first-talk harness flake) (a first run failed only check 1,
the combat-3 refusal, whose dialogue stalled after the greeting on the first talk after the relog; it passed on the
rerun: a harness timing flake on a contended node, not content). (1b) `every_task_has_a_way_out` and
`parses_the_game_lines` pass. (2) PASS: one Steel-stat account (`slayertest --prep`, combat 73) under rcarmy
(`--groups steels --runners 0`, control `{"slayer":[name],"slayer_test":true}`, counts shrunk to 3) completed ice
giants (Vannaka, 761 s), was given black demons by Krystilia, was refused the skip at 0 points, swapped them at Turael
for goblins (307 s), then dark warriors (Krystilia, Wilderness, 254 s): 3 tasks, 0 deaths, 34 min. Test-world tick
over the run (3000 ticks, 1-2 players, 7325 npcs, five test worlds sharing the node): mean 106 ms, p99 409 ms, almost
all in the npc phase; not a Slayer cost figure (that is item 3).


Status (2026-11-27): Season 1 built on branches `slayer` (see the scope section). Research spec below. Owner: **The Iron Oath** (Ned Steel; group `steels`, 22 bots: 20 fighters
on `Job::Duelist` and 2 HideRunners, per `kubectl --context rsarmy -n rsarmy get bots -l rsarmy.dev/faction=iron-oath`).
Slayer won the Oath's Season 1 vote with 1101 points (docs/FACTIONS.md, "Season 1 features").

**The short version.**
- **Present in rev 274:**
  - The **Slayer Tower's shell** is placed on the map (map square m53_55, levels 0–3), but it is empty and its doors are unscripted.
  - The **stat slot** (18) is stored and sent to the client.
  - The **Slayer skill icon** and both **level-up jingles** are in the cache.
  - Most of the **ordinary monsters** that the masters assign are spawned.
- **Absent:** every Slayer master, every Slayer-only monster (npc types and models), every piece of Slayer equipment,
  and the Fremennik Slayer Dungeon's map squares.
- **So Season 1 is one master, Vannaka**, in the Edgeville dungeon under the Oath's own seat. He assigns only the
  ordinary monsters that are already spawned and reachable, and Slayer xp is earned for them.
- **Everything else is earned in tiers:** Turael and reassignment, the tower's floors, more masters, and Slayer
  monsters and equipment.
- **The hard dependency is open question 1.** Every master needs an NPC spawn line in an existing map square.

**Source key.** OSRS wiki pages describe the August 2007 game plus later changes. The masters' task tables on them are
the *current* (2025) tables, which includes tasks added years later. Nothing found gives the January 2005 task lists,
so every task table below is labelled **current OSRS** and anything specific to 2005 is UNKNOWN unless a source says so.
- [U] *Update:Slayer Skill* (26 Jan 2005, Jagex's post copied verbatim): https://oldschool.runescape.wiki/w/Update:Slayer_Skill
- [U2] *Update:Ghosts Ahoy and Slayer Update* (15 Feb 2005): https://runescape.wiki/w/Update:Ghosts_Ahoy_and_Slayer_Update
- [S] OSRS wiki *Slayer*: https://oldschool.runescape.wiki/w/Slayer
- [T] *Turael*: https://oldschool.runescape.wiki/w/Turael
- [M] *Mazchna*: https://oldschool.runescape.wiki/w/Mazchna
- [V] *Vannaka*: https://oldschool.runescape.wiki/w/Vannaka (the earliest revision, oldid 116278 from Feb 2013, has no task list)
- [C] *Chaeldar*: https://oldschool.runescape.wiki/w/Chaeldar
- [D] *Duradel*: https://oldschool.runescape.wiki/w/Duradel
- [EQ] *Slayer equipment*: https://oldschool.runescape.wiki/w/Slayer_equipment
- [G] *Enchanted gem*: https://oldschool.runescape.wiki/w/Enchanted_gem
- [ST] *Slayer Tower*: https://oldschool.runescape.wiki/w/Slayer_Tower
- [CH] *Crawling Hand*: https://oldschool.runescape.wiki/w/Crawling_Hand
- [P07] OSRS *Slayer reward point*: https://oldschool.runescape.wiki/w/Slayer_reward_point
- [P3] RS wiki *Slayer points*: https://runescape.wiki/w/Slayer_points

## 1. The real feature

### Release and shape
- Released **26 January 2005**, members only [U][S].
  - It lets players fight creatures that were previously immune to their attacks. They are said to hoard treasure [U].
  - It is a **support skill**: a master assigns a task to kill a number of one kind of monster, and those kills give Slayer xp [U][S].
- Some targets are ordinary monsters and some are Slayer monsters. Each master draws from a different pool suited to
  different levels [U].
- A master may suggest a better-suited master, but "you can ignore that advice" [U].
- More ordinary monsters were spawned worldwide "to meet task demand" [U]. Which spawns were added is UNKNOWN.
- A task can be met by more than one kind of npc. For example, baby blue dragons count for a Blue dragons task [U].
- **New task:** at release, "you can get another by returning to a Slayer Master" [U]. Whether that was allowed before
  the current task was finished is UNKNOWN.
- **15 Feb 2005 reassignment rule** [U2][T]. A player can replace a task "with a low level assignment by talking to the
  slayer master in Burthorpe" (Turael). If they "already have a low level assignment then he won't replace it for you
  again". The stated aim was to stop players rejecting tasks until they got the creature they wanted.

### Slayer masters (all released 26 Jan 2005)
| master | where | requirement to get a task | source |
|---|---|---|---|
| Turael | Burthorpe, his house just south of the general store | none | [T] |
| Mazchna | north-east Canifis (Morytania needs Priest in Peril) | combat 20 | [M] |
| Vannaka | Edgeville Dungeon, due east of the Wilderness entrance | combat 40 | [V] |
| Chaeldar | Zanaris throne room (needs Lost City) | combat 70 | [C] |
| Duradel | Shilo Village, up the ladder in the fishing shop (needs Shilo Village) | combat 100 and Slayer 50 | [D] |

The update post names the five places: Burthorpe, Morytania, Edgeville Dungeon, Zanaris and Shilo Village [U].
- **Whether the combat requirements applied in 2005: UNKNOWN.** [S] lists "combat level limits being reinstated
  (2015)", so they existed before and were removed at some point. The 2005 values are not sourced.

### Task tables (current OSRS; the 2005 lists are UNKNOWN)
Each task has an amount range, a weight, and requirements on Slayer level, combat level and quests. A task is only
assigned when the player meets its requirements [T][V]. The weights are Jagex data published later. Using the same
weights for 2005 is our assumption.

**Turael** [T], total weight 172 (amounts current OSRS, some reduced in 2024):

| task | amount | requirements | weight |
|---|---|---|---|
| Banshees | 15–30 | Slayer 15, Cb 20, Priest in Peril | 8 |
| Bats | 15–30 | Cb 5 | 7 |
| Bears | 10–20 | Cb 13 | 7 |
| Birds | 15–30 | none | 6 |
| Cave bugs | 10–30 | Slayer 7 | 8 |
| Cave crawlers | 15–30 | Slayer 10, Cb 10 | 8 |
| Cave slimes | 10–20 | Slayer 17, Cb 15 | 8 |
| Cows | 15–30 | none | 8 |
| Crawling hands | 15–30 | Slayer 5, Priest in Peril | 8 |
| Dogs | 15–30 | Cb 15 | 7 |
| Dwarves | 10–25 | Cb 6 | 7 |
| Ghosts | 15–30 | Cb 13 | 7 |
| Goblins | 15–30 | none | 7 |
| Icefiends | 15–20 | Cb 20 | 8 |
| Kalphite | 15–30 | Cb 15 | 6 |
| Lizards | 15–30 | Slayer 22 | 8 |
| Minotaurs | 10–20 | Cb 7 | 7 |
| Monkeys | 15–30 | none | 6 |
| Rats | 15–30 | none | 7 |
| Scorpions | 15–30 | Cb 7 | 7 |
| Skeletons | 15–30 | Cb 15 | 7 |
| Spiders | 15–30 | none | 6 |
| Wolves | 15–30 | Cb 20 | 7 |
| Zombies | 15–30 | Cb 10 | 7 |

Turael awards 0 points, and only he changes another master's task [T]. Points themselves are later (see below).

**Vannaka** [V], total weight 333. This table lists only the tasks that matter for Season 1, plus the Slayer-monster
tasks that later tiers add. [V] has the full list.

| task | amount | requirements | weight |
|---|---|---|---|
| Hill giants | 40–90 | Cb 25 | 7 |
| Hobgoblins | 40–90 | Cb 20 | 7 |
| Ice warriors | 40–90 | Cb 45 | 7 |
| Ice giants | 30–80 | Cb 50 | 7 |
| Kalphite | 40–90 | Cb 15 | 7 |
| Moss giants | 40–90 | Cb 40 | 7 |
| Ogres | 40–90 | Cb 40 | 7 |
| Lesser demons | 40–90 | Cb 60 | 7 |
| Trolls | 40–90 | Cb 60 | 7 |
| Fire giants | 40–90 | Cb 65 | 7 |
| Hellhounds | 30–60 | Cb 75 | 7 |
| Blue dragons | 40–90 | Cb 65, Dragon Slayer I (partial) | 7 |
| Shades | 40–90 | Cb 30 | 8 |
| Ghouls / Werewolves / Vampyres | 10–40 / 30–60 / 10–20 | Priest in Peril (+ Cb 25/60/35) | 7/7/7 |
| Elves / Dagannoth / Otherworldly beings | | Regicide / Horror from the Deep / Lost City | 7/7/8 |
| Crabs | 40–90 | none | 8 |
| Slayer monsters: cockatrice 25, pyrefiends 30, infernal mages 45, basilisks 40, bloodveld 50, jellies 52, turoth 55, aberrant spectres 60, dust devils 65, kurask 70, gargoyles 75, nechryael 80, abyssal demons 85, … | | Slayer level as listed | 5–8 |

Vannaka also lists later tasks: gryphons need Sailing, and others such as brine rats, sea snakes and molanisks come
from later quests [V]. Mazchna's list began assigning crabs on 26 Mar 2025 [M]. These are not 2005 content.

### Slayer xp and kill rules
- Slayer xp per kill "is equal to the monster's Hitpoints multiplied by its experience bonus" [S]. The bonus is a later
  OSRS addition (UNKNOWN for 2005), so we use **xp = the monster's hitpoints**.
- Slayer xp comes "each time the player kills an assigned monster" [S]. Off-task kills give no Slayer xp (implied
  by [S]; not stated). Combat xp is unchanged.
- Slayer monsters below their level: players "do not possess the required Slayer level to attack the monster", and
  the attack stops if the level drops mid-fight [S]. The update post adds: "they are very dangerous" [U].
- Rev 274 already has an engine/content comment about this rule: "you can attack slayer npcs when they're at 0 hp"
  (`server/content/scripts/skill_combat/scripts/player/player_magic.rs2:91`).
- **Who gets credit** for a shared kill: UNKNOWN for 2005. We use the drop owner (`npc_findhero`), which is how this
  engine already gives out loot.

### Slayer points and the reward shop: not in 2005
- **RS2:** Slayer points arrived on **5 June 2008** ("Smoking Kills") [P3].
- **OSRS:** the reward point system arrived on **12 December 2013** [P07].
- In 2005 the only Slayer shop was the **equipment shop** that the masters run [U]: "some monsters need specific
  weapons or protective equipment, which the masters sell" (summarised). Points, streaks, blocking and extended tasks
  are all **out of scope** as later features.

### Slayer equipment (current OSRS shop prices [EQ]; release dates per item are UNKNOWN unless noted)
The level column is as the fetched [EQ] page gave it. Some values (facemask 10, witchwood icon 35) look like they
came out garbled; re-check them before building the tier that needs the item.
| item | Slayer level | for | price |
|---|---|---|---|
| Enchanted gem | 1 | contacting the master, **Check** = kills left | 1 coin; released 26 Jan 2005 [G] |
| Spiny helmet | 1 | wall beasts | 650 |
| Facemask | 10 | dust devils, Smoke Dungeon | 200 |
| Earmuffs | 15 | banshees | 200 |
| Bag of salt | 20 | finishing rockslugs | 10 |
| Ice cooler | 22 | finishing desert lizards | 1 |
| Mirror shield | 25 | cockatrice, basilisks | 5,000 |
| Unlit bug lantern | 33 | harpie bug swarms | 130 |
| Witchwood icon | 35 | cave horrors | 900 |
| Insulated boots | 37 | killerwatts | 200 |
| Slayer bell | 39 | molanisks | 150 |
| Slayer gloves | 42 | fever spiders | 200 |
| Leaf-bladed spear | 55 | turoth, kurask | 31,000 |
| Slayer's staff | 55 | turoth, kurask (Magic Dart) | 21,000 |
| Fungicide spray | 57 | finishing mutated zygomites | 300 |
| Nose peg | 60 | aberrant spectres | 200 |
| Rock hammer | 75 | finishing gargoyles | 500 |

- The **gem's ops** today are Activate, Check, Partner, Log and Drop [G]. Partner and Log are later features (the
  partner system was removed in 2020 and brought back in 2024 [S]). For the tiers we build, only **Activate** and **Check** apply.
- The update post names no items [U]. Which items shipped on 26 Jan 2005 is UNKNOWN, apart from the gem [G]. The
  items for monsters added later (harpies, molanisks, fever spiders, zygomites, killerwatts) are certainly later.

### Slayer locations
- **Slayer Tower** (Viggora's Folly), north-west of Canifis [ST]. It was **"first added on 17 November 2004 but was
  inaccessible"** and opened on 26 Jan 2005 [ST], which matches what rev 274 holds (section 2). The floors (current OSRS) [ST]:
  - ground floor: crawling hands (5) and banshees (15);
  - 1st floor: infernal mages (45), bloodveld (50) and aberrant spectres (60);
  - 2nd floor: gargoyles (75), nechryael (80) and abyssal demons (85).
  - The basement and rooftop (Grotesque Guardians) are later additions.
- **Fremennik Slayer Dungeon**, "an underground area east of the Fremennik Province" [U].
- Crawling hands: hp 15 and Slayer 5 [CH]. Their Slayer-xp entry on that page is per-master, which reflects the later
  experience bonus.

## 2. What already exists in rev 274
Paths are relative to `/home/mvb/rsarmy/server/`.

**Present**
- **The stat slot is stored, sent and scriptable. No guard blocks it.**
  - `engine/src/engine/entity/PlayerStat.ts:20` declares `STAT18`, and `:44` maps the name `STAT18`.
  - The compiler lowercases those names (`engine/tools/pack/Compiler.ts:84-92`, `:307`), so RuneScript can already
    write `stat_advance(stat18, …)`.
  - Saves hold 21 stats (`engine/src/engine/entity/PlayerLoading.ts:40,90`).
  - Login and every change send all of them (`engine/src/engine/entity/NetworkPlayer.ts:424-425,531-534`).
  - `STAT_ADVANCE` (`engine/src/engine/script/handlers/PlayerOps.ts:810-817`) calls `Player.addXp`
    (`Player.ts:1819`), which has no enabled-stat check.
- **The client names the slot:** `webclient/src/client/Skill.ts:3` names slot 18 `'slayer'`, and `Skill.count = 25`.
- **Skill icon:** `content/sprites/staticons2.png` index 1 is a skull pierced by a sword, the Slayer icon. It was
  checked by eye. Only index 0 is referenced (`stats.if:2573`, Runecraft; `general/interfaces/xplamp.if:390`).
- **Level-up jingles:** `content/jingles/advance slayer.mid` and `advance slayer2.mid`.
- **Slayer Tower shell (placed):**
  - Loc types 4487–4541 are in `content/pack/loc.pack:4488-4542`: `slayertower_door*`, the walls, the stairs, the
    `slayer_torch`, the corpses and the grass.
  - Their models (`skill_slayer_wall_tower_*`, `skill_slayer_stairs_tall_top_new`) are in `content/pack/model.pack:4456-4487`.
  - The floor type `slayer_tower` is at `content/pack/flo.pack:102`.
  - They are placed **only** in `content/maps/m53_55.jm2`: 3,957 placements across levels 0–3 (L0 1191, L1 1256,
    L2 1264, L3 246).
  - The entrance doors 4487–4490 sit at level 0, about 3428–3429,3535.
- **Ordinary task monsters spawned** (counts from every `content/maps/*.jm2` NPC section; names from `content/pack/npc.pack`):

| family | npc types (spawns) | where (examples) |
|---|---|---|
| Hill giants | `giant` (27) | Edgeville dungeon 3099–3122,9827–9850 (the Steels' GIANTS pen); 3042–3046,10306–10321 |
| Hobgoblins | `hobgoblin_unarmed` (63), `hobgoblin_armed` (20) | Wilderness mine 3075–3107,3742–3774 (HOBGOBLINS pen); 2905–2920,3266–3295; Edgeville dungeon 3118–3128,9871–9879 |
| Ice warriors | `icewarrior` (47) | Asgarnian ice dungeon 2822–2848,9901–9953; frozen waste 2945–2984,3857–3956 |
| Ice giants | `icegiant` (23) | 2880–2891,9927–9965; 3054–3065,9564–9571; frozen waste |
| Moss giants | `mossgiant` (22) | Varrock sewers 3157–3167,9878–9905; 2549–2556,3401–3409; 2691–2699,3204–3216 |
| Ogres | `ogre` (54) | Feldip 2496–2553,2955–3192 |
| Lesser demons | `lesser_demon` (33) | Karamja volcano 2831–2845,9552–9623; Taverley dungeon 2926–2936,9793–9810; Wilderness |
| Trolls | `death_troll_melee1..7` (43) + throwers | Death Plateau |
| Fire giants | `firegiant` (15) | Waterfall dungeon 2562–2581,9886–9897; 3046–3054,10338–10347 |
| Kalphite | `kalphite_worker` (13), `kalphite_soldier` (7) | Kalphite lair, level 2, 3463–3508,9476–9527 |
| Hellhounds | `hellhound` (7) | 2734,9688–9693; Taverley dungeon 2856–2867,9837–9851 |
| Blue dragons | `blue_dragon` (10), `babybluedragon` (9) | Taverley dungeon 2892–2917,9763–9806; 2568–2609,9431–9461 |
| Shades | `shadeshadow_level1..5` (90) | Mort'ton, Morytania 3474–3516,3267–3321 |
| Ghouls | `ghoul` (21) | Morytania 3412–3434,3458–3518 |
| Turael's list | rat 381, giantrat/giantrat1 72, bat 84, small_bat 26, brownbear 33, darkbear 12, chicken 65, duck 156, seabird 13, terrorbird 33, cow 52, dog 1, guarddog 17, dwarf_normal/chaos/mountain 76, ghost 57, goblin* 219, kalphite 20, monkey 67, scorpion/poison/king/small 110, skeleton* 164, spider/giantspider*/poisonspider/jungle/deadly_red/ice 397, wolf/whitewolf/desert/jungle/pack 129, zombie* 90 | across the map |

- **The kill hook exists.**
  - `[proc,npc_death]` (`content/scripts/skill_combat/scripts/npc/npc_death.rs2:10`) is gosub'd 167 times. That
    includes the default `[ai_queue3,_]` (`npc/npc_combat.rs2:3`) and every drop-table death script in scope
    (`drop tables/scripts/`: giant, hobgoblin, ice_warrior, ice_giant, moss_giant, lesser_demon, fire_giant, ogre
    default, kalphite_worker/soldier, hellhound, blue_dragon, …).
  - Of the 210 `ai_queue3` handlers, the 9 that skip it are quest npcs, `kalphite_queen`, `death_troll_thrower` and
    `ghast`. None of them is a Season 1 target.
  - The killer is `npc_findhero`, used the same way in `npc_default_death`.
- **The skill-tab, guide and level-up plumbing all follow the Runecraft pattern.**
  - Skill tab: `content/scripts/player/interfaces/stats.if` (the Runecraft cell is at x=0, y=188 at `:2603`; the
    next cell, x=64, y=188, is free).
  - Skill guide: `player/scripts/skill_guide.rs2:19` and `player/configs/skill_guide.dbrow:403`.
  - Level-up: `levelup/scripts/levelup.rs2:14`, `levelup/configs/levelup.dbrow:133-143` and `levelup/interfaces/levelup_runecraft.if`.
  - Stat enums: `player/configs/stat.enum` (`stats`, `stat_members` at `:69`, names).
- **Map pieces:**
  - Turael's house is in Burthorpe: a furnished, empty brick house at 2929–2934,3534–3539 (door `loc_1530` at
    2929,3536; bed, table, fireplace) in `m45_55.jm2`. It is south of the general store, whose shopkeeper is at
    2928,3546, and matches [T]'s description. The exact wiki coordinates were not checked.
  - Vannaka's corridor is in the Edgeville dungeon (`m49_154.jm2`, about 3140–3150,9908–9919; walls and torches, no npc).
  - Canifis exists (the werewolf npcs `canafis_werewolf_*` and `werewolfbanker` in `npc.pack:1031-1043`).
  - The Lumbridge swamp cave squares exist (`m48_149`, `m49_149`, `m50_149`) with no cave bugs or slimes.

**Partial**
- **Engine naming and totals.**
  - The stat is named `stat18`, not `slayer` (`PlayerStat.ts:20`).
  - `PlayerStatEnabled[18] = false` (`PlayerStat.ts:53`) leaves it out of the engine's total level (`Player.ts:1859`),
    the hiscores (`server/login/LoginServer.ts:42,78`) and spectate (`Spectate.ts:389,420`).
  - The interface packer has no case for it: `nameToStat` (`engine/tools/pack/interface/PackShared.ts:110-150`) stops
    at `thieving` = 17 and `runecraft` = 20, so `stats.if` can't say `stat_level,slayer` without a tools change.
- **The client leaves it out of Total Lvl.** `Skill.used[18] = false` (`webclient/src/client/Skill.ts:4`), and the
  skill tab's "Total Lvl" is client opcode 9, which sums only `used` slots (`webclient/src/client/Client.ts:10563-10566`).
- **The tower is a shell.**
  - `m53_55.jm2` has **no NPC section**.
  - No script handles `slayertower_door` (no `[oploc1,slayertower_door]` anywhere in `content/scripts`), so Open does nothing.
- **Unplaced locs:** `slayer_dungeon_entrance` (4499), `slayer_dungeon_exit` (4500), `slayer_kursk_statue` (4541) and
  the `cave_generic_hole_*` locs are defined (`content/scripts/_unpack/274/all.loc:1835,1854,2291`) but placed in no map.

**Absent**
- **All five masters:** no Turael, Mazchna, Vannaka, Chaeldar or Duradel in `npc.pack`, which ends at id 1358.
- **Every Slayer-only monster:**
  - The npc types are missing: crawling hand, banshee, cave crawler, cave bug, cave slime, rockslug, cockatrice,
    pyrefiend, basilisk, infernal mage, bloodveld, jelly, turoth, kurask, aberrant spectre, dust devil, gargoyle,
    nechryael, abyssal demon, desert lizard and icefiend.
  - So are minotaurs (Turael's list).
  - Their models and anims are missing too: grepping `model.pack` and `seq.pack` for those names finds only unrelated
    hits (`npc_seaslug`, `walldecor_gargoyle1_q`, `human_crawling`, the shades' temple pyre).
- **Every Slayer item:** no enchanted gem, earmuffs, nose peg, facemask, spiny helmet, mirror shield, leaf-bladed
  spear, rock hammer, bag of salt or ice cooler in `obj.pack` (3,893 entries). `gasmask` (`obj.pack:1507`) is Plague City's.
- **No Slayer varps, scripts, dbtables, categories, interfaces or skill-guide rows.**
  - `content/pack/category.pack` has some families (`cow`, `bear`, `chicken`, `giantrat`, `ice_warrior`, `black_demon`).
  - There is no task category system.
- **No Fremennik Slayer Dungeon map squares** (around m42–43_156; only m41_156/157 exist).
- **The Steels' quest gates:** Priest in Peril is 0/10 on the generic quester (`docs/quest-auto-coverage.md:44`), and
  there is no Lost City or Shilo Village spec. So Morytania, Zanaris and Shilo are closed to them today.

## 3. Season 1 subset
**One master: Vannaka, in the Edgeville dungeon, with the 10 tasks in the table below.**
- **Why him, not Turael.** All 20 Steel fighters are combat 48 or higher (`farm.rs`; Ned 73), so they pass his combat-40 gate.
  - His post is under the Oath's own seat, Edgeville, where Ada Steel swore the first Oath.
  - Two of his tasks are pens the Steels already farm (hill giants, hobgoblins).
  - Turael's Season 1 list would be cows, rats and goblins, which is no training for level-48+ fighters.

**The filter.** Start from Vannaka's real table [V]. Keep a task only if all of these hold:
1. it is not a Slayer-monster task;
2. its monster is spawned in rev 274;
3. its site is reachable without a quest the Steels lack;
4. it is not a post-2007 addition.

The Slayer level is 1 for everyone at launch, and every kept task needs Slayer 1, so the Slayer-level rule is in place
but never binds in Season 1. The combat and quest gates in [V] are enforced as the real master does.

The site column is the one `bots/target/release/webwalk route` finds from Vannaka (0,3146,9913), with `--hp 60
--combat 65`. The ETA is from full energy, rendered 2026-11-27.

| task (Season 1) | npcs that count | Cb gate | amount | weight | site the bots use (webwalk ETA from Vannaka) |
|---|---|---|---|---|---|
| Hill giants | `giant` | 25 | 40–90 | 7 | Edgeville dungeon pen 3099–3122,9827–9850 (54 ticks) |
| Hobgoblins | `hobgoblin_unarmed`, `hobgoblin_armed` | 20 | 40–90 | 7 | Wilderness mine 3075–3107,3742–3774 (226 ticks) |
| Kalphite | `kalphite_worker`, `kalphite_soldier` (not the queen) | 15 | 40–90 | 7 | Kalphite lair: **no route yet** (webwalk lacks the lair's rope entrance; a bot-side transport to add) |
| Moss giants | `mossgiant` | 40 | 40–90 | 7 | 2549–2556,3401–3409 (669 ticks, 60 coins of fares) |
| Ogres | `ogre` | 40 | 40–90 | 7 | 2496–2504,3089–3097 (727 ticks) or Feldip 2504–2553,2955–2990 (838) |
| Ice warriors | `icewarrior` | 45 | 40–90 | 7 | frozen waste (Wilderness) 2945–2984,3857–3956 (346 ticks) |
| Ice giants | `icegiant` | 50 | 30–80 | 7 | frozen waste 2947–2978,3889–3956 (383 ticks) |
| Lesser demons | `lesser_demon` | 60 | 40–90 | 7 | Karamja volcano 2831–2845,9552–9565 (399 ticks, 30 coins) or Wilderness 3014–3017,3845–3852 (327) |
| Trolls | `death_troll_melee1..7`, `death_troll_thrower*` | 60 | 40–90 | 7 | Death Plateau (364 ticks to 2864,3604) |
| Fire giants | `firegiant` | 65 | 40–90 | 7 | deep-Wilderness dungeon 3046–3054,10338–10347 (592 ticks; sturdy profile only, which every Steel is) |

- **Slayer xp per kill** = the npc's `hitpoints`, read at build time (hill giant 35, docs/COMBAT.md).
- **Scale.** The number of tasks a Steel can get depends on its combat level:
  - 48–49: 6;
  - 50–59: 7;
  - 60–64: 9;
  - 65 and up: 10.
- **Kalphite: decided to keep it.** It needs one webwalk transport (the lair rope), which is bot work, not a map change.
  If that slips, the row is turned off in the dbtable.
- **Sites webwalk can't reach today, which the bots don't use:**
  - the Asgarnian ice dungeon (ice warriors and giants);
  - the Waterfall dungeon (fire giants);
  - the Edgeville-dungeon moss giants (3157–3167,9878–9905);
  - Taverley dungeon: lesser demons are only reachable in the sturdy profile, and the hellhound part not at all.
- **Kill counting.** Each kill of a listed npc by the task holder:
  - lowers the count by one;
  - gives Slayer xp equal to the npc's hp;
  - sends the "task complete" message on the last kill.
  - Off-task kills give none.
- **The enchanted gem.** Vannaka sells it for 1 coin [G]. **Check** prints the kills left; **Activate** opens a short
  talk with Vannaka (what is my task, where are they).
- **No other shop items in Season 1.** No Season 1 task needs one. The full equipment stock comes with the tiers that
  add its monsters.
- **A new task** comes only from Vannaka, after the current one is finished. That is the 26 Jan 2005 rule as far as [U]
  states it, since the 15 Feb reassignment needs Turael (tier 1).
  - Our decision: a bot assigned a task it cannot finish keeps working it.
  - Every kept task except Kalphite has a webwalk route (table above), and Kalphite's needs the rope transport first. A
    Steel who lacks the gear for a site banks for it and goes. Nothing in Season 1 is a dead end.
- **The skill itself:**
  - Stat 18 is named Slayer and shown in the skill tab (x=64, y=188, the Slayer icon).
  - It has a skill guide page listing Vannaka's tasks and level-up messages with `advance slayer.mid`.
  - It is a members' stat (`stat_members` `^true`).
- **Left out on purpose:**
  - **Tasks:**
    - Hellhounds (Cb 75): no Steel qualifies (Ned is 73), and webwalk finds no route to either hellhound site.
    - Every Slayer-monster task (no npc types or models exist).
    - Shades: Mort'ton is in Morytania, which needs Priest in Peril.
    - Ghouls, werewolves and vampyres: Priest in Peril.
    - Blue dragons: their Dragon Slayer gate isn't met.
    - Elves, dagannoth and otherworldly beings: their quests aren't done.
    - Crabs and gryphons: post-2007.
  - **Masters:** the other four masters.
  - **Places:** the tower's doors and floors, and the Fremennik dungeon.
  - **Equipment:** every piece except the gem.
  - **Later systems:** points, streaks, blocking, partners and the experience bonus (all later).

## 4. Earned expansions
Each tier is gated by a fact read from game state: save files and the DB on the host, through slice C's
`accomplish.py`. Nothing is read through a client.
- `%slayer_tasks_done` is a new server-side varp, not transmitted. It counts completed tasks per player. It is a
  host-side ledger, not bot knowledge (memory: no-bot-convenience).
- Stat 18 xp comes from the save.

| tier | unlocks (the real feature, in release order) | gate (verifiable) | map work? |
|---|---|---|---|
| **1. Turael and reassignment** | Turael in his existing Burthorpe house: his Season 1-filtered list (bats, bears, birds, cows, dogs, dwarves, ghosts, goblins, kalphite, monkeys, rats, scorpions, skeletons, spiders, wolves, zombies) and the 15 Feb 2005 rule (swap any other master's task for one of his, not twice in a row) [U2][T]. Opens Slayer to recruits below combat 40. | The Oath completes **50 Vannaka tasks** in total (sum of `%slayer_tasks_done`) | spawn line only |
| **2. The tower's ground floor and Mazchna** | The `slayertower_door` script; crawling hands (Slayer 5) and banshees (Slayer 15) spawned in the placed tower; earmuffs; Mazchna in Canifis with his reachable tasks; Slayer-level checks on attack go live [S]. Needs the new npc types and models (open question 3). | **5 Steels finish Priest in Peril** (quest varp in the save) **and** the Oath's total Slayer level reaches **500** | spawn lines in m53_55's empty NPC section |
| **3. The tower's 1st floor, and the Morytania and dungeon tasks** | Infernal mages (45), bloodveld (50), aberrant spectres (60) with the nose peg; Vannaka's shades, ghouls and werewolves; blue dragons once Dragon Slayer is done; hellhounds once a Taverley-dungeon route exists | **one Steel at Slayer 50**, and the Oath's first **Dragon Slayer** | spawns only |
| **4. The tower's 2nd floor and Chaeldar** | Gargoyles (75) and the rock hammer, nechryael (80), abyssal demons (85); Chaeldar in Zanaris (combat 70, Lost City) | **one Steel at Slayer 75** and **Lost City** done by 3 Steels | spawns only |
| **Season 2** | Duradel and Shilo Village (combat 100, Slayer 50); the Fremennik Slayer Dungeon (cave crawlers, rockslugs, cockatrice, pyrefiends, basilisks, jellies, turoth, kurask, with the mirror shield, bag of salt and leaf-bladed spear); the Lumbridge swamp cave's bugs and slimes if their placement needs locs; desert lizards | Tier 4 and the Season 2 charter | **yes**: the dungeon's map squares and `slayer_dungeon_entrance` placement |

The tier gates are thresholds inside the approved direction (memory: decide-small-design-calls). They're set so tier 1
lands within about the first week at the measured kill rates, and tier 4 needs months of the whole Oath working.

## 5. Build plan

### Content (server/content, branch `rsarmy`)
- **`scripts/skill_slayer/` (new):**
  - `configs/slayer.varp`, kept server-side, not transmitted:
    - `slayer_task` (task enum id);
    - `slayer_count`;
    - `slayer_master`;
    - `slayer_tasks_done`;
    - `slayer_turael_swap` (tier 1).
  - `configs/slayer_task.dbtable` + `.dbrow`: one row per task, with
    - the task name;
    - the npc list, or a new `category` per family (`category.pack` gets `slayer_hill_giant`, …, and each in-scope `.npc`
      gets `category=`);
    - the amount range, weight, Cb gate, Slayer gate and quest gate;
    - the master(s).
  - `scripts/vannaka.rs2`, Vannaka's dialogue:
    - "I need another assignment": a weighted roll over the rows the player meets. The message names the monster and the amount.
    - "Do you have anything for trade?": the shop.
    - The combat-40 refusal.
  - `scripts/slayer_kill.rs2`, `[proc,slayer_kill]`, called from `[proc,npc_death]` (`npc_death.rs2`) with the hero:
    - match the dead npc's category against `%slayer_task`;
    - `stat_advance(stat18, hp*10)` (xp is stored ×10: `pickpocket.dbrow` gives the man 80 for 8 xp);
    - lower `%slayer_count`;
    - on 0, the completion message and `%slayer_tasks_done += 1`.
  - `scripts/enchanted_gem.rs2`: `[opheld1]` Activate (a talk with your master) and `[opheld2]` Check ("…; only N more to go."). The exact 2005 wording is UNKNOWN; we write ours.
  - `configs/slayer.inv`: Vannaka's equipment shop (gem only in Season 1).
- **The NPC and the obj:**
  - `vannaka` npc config: a human idk-based appearance from existing kits, ops Talk-to and Trade.
  - `enchanted_gem` obj: an existing gem model as a stand-in, like Tele Other's stand-in anims; cost 1, members.
  - These are cache additions.
- **Map:** one NPC spawn line for Vannaka in `maps/m49_154.jm2` (about 3146,9913). See **open question 1**.
- **Skill tab and guides:**
  - `player/interfaces/stats.if`: a Slayer cell at x=64, y=188. Copy the Runecraft cell's components, use
    `graphic=staticons2,1`, and add the "View Slayer advancements" option.
  - `player/scripts/skill_guide.rs2`: `[if_button,stats:slayer] @skill_guide(stat18, 0)`, plus a `skill_guide.dbrow`
    row (Season 1 tasks by combat gate).
  - `levelup/`: `levelup_slayer.if`, a `levelup.dbrow` row (jingles `advance slayer` / `advance slayer2`) and
    `[advancestat,stat18]`.
  - `player/configs/stat.enum`: add Slayer to `stats`, `stat_members` (`^true`) and the names.

### Engine (server/engine): tools only, plus naming. Decided: make the change.
`PackShared.ts nameToStat` gets `case 'slayer': return 18`. `PlayerStat.ts` renames `STAT18` → `SLAYER` and sets
`PlayerStatEnabled[18] = true` (`PlayerStatFree[18]` stays false). That puts Slayer in hiscores and in the engine's
total level. No packet changes and no runtime logic.
- **Without it**, `stats.if` can't bind the stat at all.
- **The client's Total Lvl** still leaves Slayer out (`Skill.used[18]`). That is **open question 2**.

### Bots (bots/crates/swarm)
**`slayer.rs` (new)** sits **on top of `farm.rs`, not beside it** (memory: one-system-not-parallel). A Slayer task picks
the fighter's pen instead of the fill order in `PENS`:
- **Task to pen.** `GIANTS` and `HOBGOBLINS` exist. Add `Pen`s at the sites in the section 3 table:
  - moss giants;
  - ogres;
  - a frozen-waste pen for ice warriors and ice giants;
  - lesser demons;
  - trolls;
  - fire giants;
  - kalphite, plus the lair-rope webwalk transport.

  Each new pen gets its `food`, `min_hp`/`min_att`, a webwalk route (`Action::Travel`), and an entry in
  `bots/data/npc_attack.json` so the flick controller (`duel.rs` `prayer_choice`, docs/PRAYER.md) picks the right
  Protect prayer.
- **Getting a task.** `Action::Travel` to Vannaka, then the quest module's `Do::Talk` with the "assignment" choice.
  Parse the task and amount from the npc dialogue text, the way a player reads it.
- **Counting.** The bot counts its own kills of the task npcs, and checks with the gem's **Check** message on arrival
  at a pen, on every bank trip, and when its count reaches 0. It never reads a varp.
  - On "completed your task", it travels back to Vannaka.
  - It buys a gem (1 coin) on its first visit.
- **Death.** Death and recovery are unchanged (memory: deaths-ok-progression-first). The task survives a death.
- **Control and status.**
  - The control key `"slayer": N` sets how many Steels run Slayer, and the rest keep farming.
  - A `SLAYER <bot>:` status line every 5 min gives the task, kills left, tasks done and Slayer xp/h.
  - `triage.py` classes a new job×place.

### Tick cost against the job it replaces
- **The same cost per tick in the pen.** A Slayer fighter is a `farm.rs` fighter in a pen: the same OPNPC2 and flick
  batches per tick.
- **Extra server work:**
  - **One script call per kill.** `slayer_kill` is a few varp reads and writes plus `stat_advance`. It runs about once a
    minute per fighter.
  - **Task switches.** A task is 30–90 kills, roughly 0.5–1.5 h at the giants' rate, so a fighter switches at most about
    twice an hour. Each switch is one extra trip to Vannaka and on to a new pen. At webwalk's waypoint cadence that's
    about 100–300 move clicks an hour, against about 6,000 ticks an hour of fighting.
  - Server pathfinding costs about 26 ms per tick for all ~490 players (docs/SCALE-100K.md, measured 2026-11-21), so
    the switch traffic adds well under 1% to that share.
- **Spread.** Tasks spread the Steels over more sites than the six pens, so dense-area player-info costs go down, not up.
- **Expectation:** flat. This must be **measured**, not assumed.

### Size
About **8 agent-days**:
- **Content, 3:** varps, dbtable, kill hook, Vannaka, the gem, the shop, the skill tab, the guide, level-up, and the local test.
- **Engine tools and naming, 0.5.**
- **Bots, 4:** `slayer.rs`, 7 new pens with routes and the lair-rope transport and attack styles, gem and dialogue parsing, and status.
- **Deploy and measurement, 0.5.**

Tier 2 adds an unknown amount for importing npc models (open question 3).

### Exit criterion
1. **The live run.** All 20 Steel fighters run Slayer for at least 1 h on world-0, and each completes at least one
   Vannaka task. This is shown in `SLAYER` lines and Slayer xp in the saves.
2. **The tick.** `scripts/ticks.sh 300` taken during that hour is within noise of
   `docs/bench/2026-11-26-baseline.json`:
   - that baseline is **mean 137.3 ms, p50 129.9, p99 252.6** at 498 players and 7,324 npcs, with 0 over-budget ticks;
   - the bar is **mean ≤ 144 ms (+5%), p99 ≤ 265 ms**, and under the 300 ms Season-1 ceiling;
   - quote the measured numbers in the ADR.
3. **The local test.** It covers:
   - assign;
   - an off-task kill gives no Slayer xp;
   - an on-task kill gives hp in xp;
   - Check shows the right count;
   - completion;
   - the combat-40 refusal.

## 6. Open questions for the user
1. **Is an NPC spawn line a "map change"?** Every master, Vannaka included, needs one line added to an existing
   `.jm2` NPC section. It changes no terrain and no locs, and tier 2's tower monsters need the same thing. If it counts
   as a map change, Slayer can't ship in Season 1 at all. Our default reading: it is allowed (an NPC is a cache addition).
2. **May Slayer count in the client's own "Total Lvl"?** That needs a one-line webclient change (`Skill.used[18] = true`).
   It changes no packet, but it is client code. Without it, the skill tab's total leaves Slayer out, while the engine
   and hiscores include it.
3. **New npc models for Slayer monsters (tier 2+).** Rev 274 has none (crawling hand, banshee and the rest). Faithful
   monsters need models and anims imported from a later RS2 cache. Is importing later-cache models acceptable as a
   "cache addition"? Or should the tiers wait until we have a source we're happy with?
