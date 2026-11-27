# Later-cache imports (Season 1)

One tool brings NPCs, locs, objs, map squares, models, anims, sprites and music from a later RuneScape cache into
our rev-274 content, in our source format and with our ids. The user ruled on 2026-11-27 that the five features (the
Abyss, Farming, Slayer, Blast Furnace and Castle Wars) may import what 274 lacks. Nobody hand-rolls a converter.

- Tool: `bots/tools/cache_import.py` (Python 3.12, stdlib only). `--help` lists the commands.
- Client check: `bots/tools/cache_import_check.mts` decodes every import in a *built* cache with our own webclient's
  decoders (see "Proving an import").
- **Engine dependency:** engine branch `cache-import` (`/home/mvb/rsarmy/wt/engine-cache-import`, commit `04a05c4d`).
  The world-map packer (`tools/pack/map/Worldmap.ts`) had a hard-coded colour table for exactly 274's 103 floor types.
  Any imported flo crashed the pack, so every map or box import needs this fix. Until the orchestrator merges it into
  engine `rsarmy`:
  - If you have no engine branch, build test worlds with
    `scripts/testworld.sh image <feature> /home/mvb/rsarmy/wt/content-<ws> /home/mvb/rsarmy/wt/engine-cache-import`.
  - If you have your own engine branch (Farming, and Slayer from `stats-18-19`), merge engine `cache-import`
    (`04a05c4d`) into it and keep passing your own engine dir.
- Proof imports are on content branch `cache-import`: the Abyss square, the abyssal leech, the Falador allotment
  with its 141 stage locs, the Blast Furnace conveyor belt, the Slayer and Farming skill icons, and one jingle.
  Owners may merge that branch as a shared base. It already holds the Abyss square and the allotment, so later
  rebases have less to move.

## The source: rev 377 (2006-05-02)
`fetch` downloads OpenRS2 cache **657** (`runescape`, build 377, 11 of 11 indexes valid) into
`~/.cache/rsarmy/later-cache/377/`, which is never in git. It sends a generic User-Agent and nothing else. Rev 377 is
the last pre-JS5 cache, so its containers are the same as 274's: `main_file_cache.dat/idx0-4`, jag archives, and
gzip'd models, anims, maps and midis. Its formats differ from 274's only in the config opcodes and interface type
listed under "What can't be imported". Every config archive decodes byte-exactly with the tool's decoders. The
tool fails on any unknown opcode, so a wrong decoder can't hide.

```
python3 bots/tools/cache_import.py fetch                # once per host; already done on MVB-Desktop
```
A second source (`--rev 317`, OpenRS2 876) is wired for fetch and inspect, but no feature needs it. Some of
today's Farming content is newer than 377 (see the table). It exists only in JS5-era caches (rev 400+), which this
tool does not read. See "Questions".

## Find
```
cache_import.py list npc --name 'abyssal|leech'          # id, name, combat level, ops
cache_import.py list loc --name 'patch' ;  list obj --name 'pouch' --ids 3894-9999
cache_import.py show loc 8550                            # every field; multilocs print their child table by value
cache_import.py show npc 2263                            # also lists the seqs on the same animsets (attack/death anims)
cache_import.py find-loc 9100 9093                       # which squares place these locs, and where
cache_import.py show map 47 75 --summary                 # the locs and floors used in a square
cache_import.py show map 30 77 --box 14,27,38,47 --level 0 [--json]   # placements in a tile box, read-only
cache_import.py list map ;  list sprite ;  show interface 3917 ;  list interface --name Slayer
cache_import.py list midi ;  list seq --ids 2179-2183 ;  list flo ;  list idk ;  list varbit --ids 700-720
```
Kinds: `obj loc npc seq spotanim model map idk flo varp varbit interface sprite midi animset texture`. Seqs have no
names in any cache. To find an NPC's attack, block and death anims (server params, not in the NPC config), use
`show npc`. It lists the seqs that share its animsets. For a loc's anim, read `anim` in `show loc`.

## Import
```
C=/home/mvb/rsarmy/wt/content-<ws>
cache_import.py import npc 2263 --into $C                # + its models, ready/walk seqs, their animsets and frames
cache_import.py import seq 2181 2182 2183 --into $C      # its attack/block/death anims
cache_import.py import loc 8550 --into $C                # a multiloc: the parent and every child as plain locs
cache_import.py import obj 4041 4155 4157 --into $C      # 4157 is a cert: imports 4156 and adds cert_<name>
cache_import.py import map 47 75 --force --into $C       # a whole square: terrain + locs (+ floors, locs, models)
cache_import.py import box 30 77 --box 14,27,38,47 --to 46,152,25,11 --terrain --apply --into $C
cache_import.py import sprite staticons2 --frames 1,2 --name staticons2_377 --into $C
cache_import.py import sprite mapscene --frames 56-63 --append-to mapscene --into $C
cache_import.py import jingle 360 --into $C   (or: import midi <id> for songs/)
cache_import.py verify --into $C                         # imported models/animsets parse, pack files are sane
```
What it writes, all in the content checkout:

| asset | file | pack line |
|---|---|---|
| loc/npc/obj/seq/spotanim/idk/flo config | `scripts/_import/r377/configs/<kind>/<name>.<kind>`, one per asset | `pack/<kind>.pack`, next free id |
| npc/obj/idk/spotanim model | `models/_import/r377/mdl377_<later id>.ob2` (raw, as cached) | `pack/model.pack` |
| loc models | `models/_import/r377/loc377_<loc id><shape suffix>.ob2` | `pack/model.pack` |
| animset (frames + base) | `models/_import/r377/animset377_<file>.anim` | `pack/animset.pack`; every frame in `pack/anim.pack` |
| map square | `maps/m<x>_<z>.jm2` (our `NPC`/`OBJ` spawn lines are kept) | `pack/map.pack` (`m`/`l` names) |
| sprite | `sprites/<name>.png` + `sprites/meta/<name>.opt` | none (sprites go by name) |
| midi | `jingles/` or `songs/<name>.mid` | `pack/midi.pack` |
| mapping | `scripts/_import/import-map.json` (generated) and `scripts/_import/r377/meta/*.json` | |

Rules the tool applies:
- **Names are deterministic:** `loc377_<id>`, `npc377_<id>`, `obj377_<id>`, `seq377_<id>`, `spot377_<id>`,
  `idk377_<id>`, `flo377_<id>`, `mdl377_<id>`, `animset377_<file>`, `midi377_<id>`. The same later asset gets the
  same name on every branch. Scripts refer to configs by name, so ids can move at merge time and scripts don't
  change. Only `.jm2` files and pack files carry ids.
- **Reuse:** when a later id is the same thing as our 274 config with that id, the tool uses ours and keeps its
  server scripts. Examples are trees, doors, floors and Castle Wars' `castlewars_*` locs.
  - "The same thing" means equal on identity fields: for a loc, name, models, ops, size, blocking, active, anim and
    multi (`Importer.IDENTITY` lists them per kind).
  - Cosmetic later edits, such as a desc's capitals, recolours or lighting, don't block reuse. Our 274 version wins,
    and the import prints a `note:` line naming what differs.
  - This reuses 4179 of 4671 locs, 1166 of 1359 NPCs, 3426 of 3894 objs and 102 of 103 flos.
  - A model is reused when its bytes are identical. The comparison reads the built 274 cache
  `/home/mvb/rsarmy/server/engine/data/pack` (`--ours <dir>` to change it). The tool refuses to run without it,
  unless you pass `--no-reuse`, because names would then differ from other owners' imports.
- **Frames keep their later ids.** An imported animset's frame `f` becomes `anim_<f>` at id `f` in `anim.pack`.
  Rev 377 frame ids extend 274's (0 to 10099 are ours), so `.anim` bytes are copied unchanged. A frame id that's
  already ours gets a fresh id and the `.anim` header is patched.
- **Loc models** are named after the loc. Our source format (`LocConfig.ts`, `LocShapeSuffix`) finds a loc's models
  by `<base><shape suffix>`, so a model used by two locs is stored twice.
- **Loc recolours:** the source holds rgb15 and the packer converts it to hsl16. The tool inverts that conversion
  exactly. If no rgb15 maps to a value, it uses the nearest one and warns.
- **Server-side fields** aren't in any client cache: NPC stats and params (attack anims, hitpoints), obj weight,
  wearpos, tradeable and params. Each imported config ends with a comment saying so. Add them by hand.
- **Idempotent:** a re-run skips assets whose pack line and file exist. `--force` rewrites them, keeping the ids.

### Multilocs and multinpcs (farming patches, Abyss obstacles)
Rev 377 locs with opcode 77 and NPCs with opcode 106 are varbit-driven: the client shows `children[varbit value]`.
The 274 client cannot decode that. The tool imports **every child as a plain loc or NPC**, imports the parent as a
plain config without the opcode, and writes the table to `import-map.json` under `multiloc` and `multinpc`:
`{parent, parent_id, varbit, varp, varbit_def: {basevar, startbit, endbit}, children: [{value, later, name, id}]}`.
The loc config also carries the table as a comment. The Farming owner's engine overlay draws a patch per player
by sending the child for that player's value with the existing `LocAddChange`.

In `import map` and `import box`, a placed multiloc becomes its **value-0 child**, which is what a fresh 377 client
shows. A child of -1 means nothing is placed. `--multi parent` places the parent instead; that parent is usually
invisible. Every such placement is listed in the square's meta file (`multiloc_placements`).

### Maps and boxes
- `import map <mx> <mz>` converts the later land and loc files to `.jm2`. It remaps floor ids (raw = flo + 1) and
  loc ids, and imports each floor and loc used (or reuses ours). Our existing square needs `--force`. Its NPC and
  OBJ spawn lines are kept.
- `import box <mx> <mz> --box x1,z1,x2,z2` takes only part of a square:
  - Without `--apply`, it prints `.jm2` LOC lines with our ids. It still writes the imported configs, so to only
    look, use `show map --box`.
  - `--to TMX,TMZ,DX,DZ` moves the box onto our square at local `(x+DX, z+DZ)`.
  - `--terrain` also takes the land tiles: heights, floors and flags.
  - `--apply` writes into our square, replacing our locs (and with `--terrain`, our tiles) inside the moved box,
    on every level unless you pass `--level`.
  - The Blast Furnace chamber is an example: `import box 30 77 --box 14,27,38,47 --to 46,152,25,11 --terrain --apply`.
- **NPC spawns are in no client cache**, 274 or 377. They are server data, so the importer can't extract spawns
  from a box. Write spawn lines by hand.
- After a map or box import, regenerate webwalk (`scripts/gen-webwalk.sh`, the `webwalk` skill).

### Sprites
`list sprite` names the 377 media sprites. Names are recovered from interface references and a known list; five
remain hashes. `import sprite <name> --frames ... --name <ours>` writes a new sheet. `--append-to mapscene` (or
`mapfunction`) adds frames to our sheet so that later indexes match. Use it when imported locs carry
`mapscene`/`mapfunction` values past our 56 icons; otherwise the tool drops those fields with a warning. The
appended sheet is rewritten as one row.

## Proving an import
The test-world image packs with `BUILD_VERIFY=false` (`infra/docker/engine.Dockerfile`). To prove it locally
without a cluster:
```
S=<scratch dir>; mkdir -p $S/server
rsync -a --exclude .git --exclude node_modules --exclude 'data/pack' --exclude 'data/players' --exclude '*.sqlite' \
  /home/mvb/rsarmy/wt/engine-cache-import/ $S/server/engine/
ln -s /home/mvb/rsarmy/server/engine/node_modules $S/server/engine/node_modules
rsync -a --delete --exclude .git $C/ $S/server/content/
source ~/.nvm/nvm.sh && nvm use 24
(cd $S/server/engine && printf 'BUILD_VERIFY=false\n' > .env && npx tsx tools/pack/Build.ts)
cd /home/mvb/rsarmy/server/webclient && /home/mvb/rsarmy/server/engine/node_modules/.bin/tsx \
  <root worktree>/bots/tools/cache_import_check.mts $S/server/engine/data/pack $S/server/content
```
The check must run from the webclient directory, so that its `#/` import paths resolve to the client. It runs the
client's own `LocType`/`NpcType`/`ObjType` decoders: each imported config must end exactly at its entry. It decodes
`SeqType`/`SpotType`/`IdkType`/`FloType` over the whole archive, `Model.unpack`+`load` on every imported model, and
`AnimFrame.unpack` on every imported animset. It runs `ClientBuild.loadGround`+`loadLocations` on every imported
square, which loads each placed loc's models. It also runs `Pix32.depack` on imported sprite frames and checks that
each imported midi is MIDI. Then build the test world as usual and look at it.

## Ids and merges: five owners on five content branches
Pack-file ids **will** collide. Two branches that import different assets both append at the same next free id.
Names never collide, because they're deterministic. The procedure, run by the orchestrator for each content
branch in turn:

1. In the incoming branch's checkout, with a clean tree, rebase its ids onto the target's **current tip**:
   `cache_import.py rebase-ids --into <incoming checkout> --onto <target ref>`, then commit. For every pack file
   the branch added lines to, the file becomes the target's file plus the branch's additions.
   - A name the target already has takes the target's id.
   - An addition keeps its id when the target has it free, and otherwise moves to the next free id.
   - Moved loc, NPC, obj and flo ids are rewritten in the branch's changed `.jm2` files. Moved frame ids are patched
     in the imported `.anim` headers.
   - The `cache-import` proof branch was tested this way: two branches imported the same Abyss square with
     different ids (3522 placements rewritten), and the result was byte-identical to the target's square.
2. In the target checkout, `git merge <incoming>`, then
   `cache_import.py resolve-merge --into <target checkout> --theirs <incoming>`. It does three things:
   - It takes every pack file the incoming branch changed whole, conflicted or not. Git's line merge can silently
     duplicate pack lines, and the tested merge did so in `anim.pack`.
   - It regenerates `import-map.json`.
   - It runs `verify`: no duplicate ids or names, no conflict markers, no id past the 274 caps.

   A `.jm2` that conflicts after step 1 means both branches changed the same square for different reasons. Resolve
   it by hand.
3. Commit, pack and run the check, as in "Proving an import".

Rebase immediately before merging: if the target moves on in between, the superset property is lost.

**Not covered by the tool:** `interface.pack`, `interface.order` and `synth.order`. Hand-made interfaces are being built
in parallel (the Castle Wars overlay, the Blast Furnace gauge, the tool leprechaun store), so their component ids
will collide too. `rebase-ids` and `resolve-merge` leave them alone, and the orchestrator resolves them by hand. Don't
hand-edit `import-map.json`. It's derived from pack names and the meta files (`cache_import.py reindex --into ...`).

**Id budgets (hard limits of the frozen 274 client):**
- **NPC ids stop at 2047**, because `NPC_INFO` sends the type in 11 bits (`Client.ts`: `NpcType.list(buf.gBit(11))`).
  `npc.pack` is at 1359, so **all five features share about 688 NPC ids**.
- Multinpc children count against that budget. Import only the NPCs you place.
- The tool refuses ids past the cap, in import and in `rebase-ids`.
- Floors stop at 255, and underlays at 173 (a `.jm2` floor is one byte, and an underlay is stored as id + 81).
- Everything else is `g2` (65535). Objs stop at 65023, because a seq's held-item replacement sends obj + 512.

## What can't be imported, and what happens to it

| later data | 274 client | what the tool does |
|---|---|---|
| loc opcode 77 / npc opcode 106 (multiloc/multinpc on a varbit or varp) | unknown | children imported as plain configs; table in `import-map.json`; maps place child 0 |
| obj opcode 115 `team` (Castle Wars hoods/cloaks, team capes) | unknown | dropped with a warning; the "don't attack your team" menu rule needs server logic |
| npc opcode 107 (not clickable) | unknown | dropped with a warning |
| flo opcode 7 (minimap colour) | unknown | dropped; the minimap uses the floor colour |
| seq opcode 12 | unknown | dropped with a warning |
| interface component type 8 (hover text box) and the 377 interfaces | no type 8 | inspect only (`list/show interface`); build our own `.if` from what `show` prints |
| varp/varbit definitions | 274 has client varps, but locs/NPCs can't use varbits | inspect only; the multiloc table carries the varbit's varp and bits |
| `forceapproach` with more than one blocked side | our source names one side | dropped with a warning |
| `mapscene`/`mapfunction` past our 56 icons | index past the sheet | dropped with a warning unless `import sprite ... --append-to` adds the icons first |
| a loc with two models for the same non-centre shape | uses the first | the second is dropped with a warning |
| models using a texture id at or above our 50 textures | no texture | import fails (none seen so far; 377 has the same 50) |
| NPC spawns, shops, drops, stats, params, server scripts | not cache data | write them |
| sound effects | not in either cache (274 synths are ours) | nothing |

Rev 377 models and animsets use the same format as 274's (checked by loading them with the 274 client's decoders).
Some later models are empty on purpose (railing loc 83); they load as empty in our client too.

## Where each feature's assets are in rev 377
Ids are rev 377. The rows were verified with the tool on 2026-11-27. "In 274" marks what we already have: reuse
it, don't import a duplicate.

| feature | what | rev 377 |
|---|---|---|
| **Abyss** | square | **47,75** (land 160, loc 161; 4565 tiles, 3522 locs); our 47,75 is an empty void square, replaced with `--force` (proof branch has it) |
| | rifts | locs 7129–7141 (Fire, Earth, Body, Cosmic, Nature, Chaos, Law, Death, Water, Soul, Air, Mind, Blood), 7171 Abyssal rift |
| | outer-ring obstacles | multilocs 7142–7153 on **varbit 625** (children 7154 Passage, 7156 Blockage, 7158–7160 Rock, 7161–7163 Tendrils, 7164 Gap, 7165–7167 Boil, 7168–7170 Eyes) |
| | NPCs | 2263 Abyssal leech (proof branch), 2264 Abyssal guardian, 2265 Abyssal walker, 1615 Abyssal demon; Mage of Zamorak 2258/2259/2261 (and 2753–2755), Dark mage 2262 |
| | objs | pouches 5509 small, 5510/5511 medium, 5512/5513 large, 5514/5515 giant (second id = degraded); 5518/5519 scrying orb, 5520 abyssal book |
| **Farming** | patches (multiloc parents, each on its own varbit) | Falador south (47,51): allotments **8550** (varbit 708, proof branch) and 8551 (709), flower 7847 (728), herb 8150 (780), compost bin 7836 (740); Catherby (43,54): allotments 8552/8553, flower 7848, herb 8151, compost 7837; Ardougne (41,52): allotments 8554/8555, flower 7849, herb 8152, compost 7839; Morytania (56,55): allotments 8556/8557, flower 7850, herb 8153, compost 7838 |
| | hops, bushes, trees, fruit trees | hops 8173 (40,48 Yanille), 8174 (43,52 Entrana), 8175 (50,51 Lumbridge), 8176 (41,55 McGrubor's); bushes 7577 (49,52 Champions' Guild), 7578 (45,50 Rimmington), 7579 (40,60 Etceteria), 7580 (40,50 Ardougne); trees 8388 (45,53 Taverley), 8389 (46,52 Falador), 8390 (50,54 Varrock), 8391 (49,50 Lumbridge); fruit trees 7962 (38,53 Gnome Stronghold), 7963 (38,49 Tree Gnome Village), 7964 (43,50 Brimhaven), 7965 (44,53 Catherby) |
| | NPCs | gardeners 2323 Elstan, 2324 Dantaera, 2325 Kragen, 2326 Lyra, 2327 Francis, 2330 Garth, 2331 Ellena, 2333 Vasquen, 2335 Dreven, 2336 Taria, 2337 Rhazien, 2338 Torrell, 2339 Alain, 2340 Heskel, 2341 Treznor, 2342 Fayeth, 2343 Bolongo, 2344 Gileth; 3021 Tool Leprechaun; 2233/2572 Olivia; 3299 Martin the Master Gardener |
| | objs | rake 5341, seed dibber 5343, secateurs 5329, trowel 5325, watering cans 5331–5340, plant pots 5350/5354/5356, compost 6032, plant cure 6036, basket 5376; 71 seeds (`list obj --name 'seed$'`) |
| | icon | `staticons2` frame 2 = Farming skill icon (proof branch: `staticons2_377`) |
| | interfaces | 15614 tool leprechaun store ("Amazing Farming Equipment Store"); 3917 the 377 skills tab (Slayer/Farming slots use `staticons2,1`/`,2`) |
| | **not in 377** | snape grass seed and white lily seed (2015–16); a placed Gnome Stronghold *tree* patch (only the four tree patches above are placed) |
| **Slayer** | masters | 70 Turael, 1596 Mazchna, 1597 Vannaka, 1598 Chaeldar, 1599 Duradel |
| | monsters | 1648/1650/1653/1655 Crawling Hand, 1600 Cave crawler, 1612 Banshee, 1622 Rockslug, 1620 Cockatrice, 1633 Pyrefiend, 1616 Basilisk, 1643 Infernal Mage, 1618 Bloodveld, 1637 Jelly, 1626–1631 Turoth, 1604–1607 Aberrant specter, 1624 Dust devil, 1608 Kurask, 1610 Gargoyle, 1613 Nechryael, 1615 Abyssal demon; also 1831 Cave Slime, 1832 Cave Bug, 1827 Wall Beast, 2804 Desert Lizard, 2783 Dark Beast, 3346/3347 Zygomite, 3068 Skeletal Wyvern, 3201 Killerwatt, 3153 Harpie Bug Swarm, 2801 Mogre |
| | objs | 4155 enchanted gem, 4156 mirror shield, 4158 leaf-bladed spear, 4160 broad arrows (+4172–4175 stack models), 4161 bag of salt, 4162 rock hammer, 4164 facemask, 4166 earmuffs, 4168 nose peg, 4170 slayer's staff, 4551 spiny helmet, 6696 ice cooler, 6708/6720 slayer gloves, 7159 slayer boots, 7421–7432 fungicide |
| | icon | `staticons2` frame 1 = Slayer skill icon (proof branch) |
| | in 274 already | the Slayer tower's models and locs (`skill_slayer_*`, 29 models, 24 locs) |
| **Blast Furnace** | chamber | square **30,77**, box local x 14–38, z 27–47, all levels; onto our 46,152 with `--to 46,152,25,11 --terrain` (tested: 365 locs, 955 tiles, packs and loads) |
| | locs | 9085–9087 stoves, 9088 coke, 9089 gauge, 9090 pump, 9092 dispenser (multiloc on varbit 936) → 9093–9096, 9097 pedals, 9098 melting pot, 9100/9101 conveyor belt (9100 on proof branch), 9102/9103 drive belt, 9104/9105 cogs, 9116/9117 and 9120/9121 pipes; floor details 9126–9137 use mapscene 56–63 (`import sprite mapscene --frames 56-63 --append-to mapscene`) |
| | NPCs / objs | 2553 Blast Furnace Foreman (2564 Ordan, 2565 Jorzik); 6448 spadeful of coke; the conveyor belt's anim is seq 2437 |
| | interfaces | 14578 Blast Furnace plan, 14594 temperature gauge (inspect with `show interface`; rebuild as our `.if`) |
| **Castle Wars** | in 274 already | the surface squares (36–38, 47–49) and 86 `castlewars_*` locs (4377 onward). Reuse keeps them: tested with `import map 37 148`, 26 locs and 5 floors were reused, including the two exit portals, whose rev 377 desc differs only in capitals |
| | underground | squares **37,148** (4790 locs in 377 against our 576), 38,148 (922), 36,148 (768): the tunnels and waiting rooms; `import map ... --force` replaces ours |
| | NPCs | 1526 Lanthus, 1532–1535 Barricade |
| | objs | 4041/4042 hooded cloak (team 1/2: the team opcode is dropped), 4045 explosive potion, 4047 climbing rope, 4049 bandages, 4051 toolbox, 4053 barricade, 4055 manual, 4067 ticket, 4068–4072 / 4503–4512 decorative armour, 4513–4516 Castlewars hood/cloak |
| | interfaces | find with `list interface --name ...`; inspect only (rebuild as our `.if`) |

Jingles: rev 377 midis are unnamed, and the level-up jingle ids live in the 377 client code, not the cache. Ids 0–345
match ours (325 are byte-identical), and ids 346–646 are new (286 of them present). The Farming and Slayer level-up jingles are among them but are
unidentified. The proof imported 360 as `midi377_360`.

## Questions for the user
- Snape grass and white lily (today's allotment and flower crops) exist only in JS5-era caches. Should they be
  dropped from Season 1, given stand-in stage models of our own, or imported through a JS5 reader (a new tool)?
