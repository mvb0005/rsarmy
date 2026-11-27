# Farming: later-cache imports (rev 377), F1

Imported with `bots/tools/cache_import.py` into content branch `farming` (ids rebased onto content `rsarmy` on
2026-11-27; names are deterministic, ids move at merge). Data generated from them by `bots/tools/gen-farming.py`.

| kind | rev 377 ids | what |
|---|---|---|
| loc (multiloc parents) | 8550 8551 7847 8150 7836 (Falador), 8552 8553 7848 8151 7837 (Catherby), 8554 8555 7849 8152 7839 (Ardougne) | the patches and bins; each parent gets `category=farming_patch` |
| loc (children) | every child of those parents (allotment 8535-8686, flower 7840-7934, herb 8132-8149, bin 7808-7831) | the stages a player is sent through the loc view |
| loc (scenery) | 7517 7518 7519 7526 8719 | fences and soil decor, placed by the box swaps |
| map boxes | 47,51 local 41,38-52,49; 43,54 local 52,2-63,13; 41,52 local 37,41-48,52 | `import locs ... --multi parent --apply` (locs only; terrain not yet: `import box --terrain`) |
| npc | 2323 Elstan, 2324 Dantaera, 2325 Kragen, 3021 Tool Leprechaun, 2234 Master Farmer, 2304 Sarah | spawns hand-placed (no cache has spawns) |
| obj | seeds 5096-5106, 5291-5311, 5318-5324; tools 5325 5329 5331 5333-5340 5341 5343; 6032 6034 6036 6055; produce 5504 5982 5986 6010 6012 6014 5931 5970; sacks 5418-5479, baskets 5376-5387; and their notes | |
| seq | 2273 rake, 2282 pick, 2283 compost, 2286 herb pick, 2288 cure, 2291 dibber, 2292 bin, 2293 water (830 = our human_dig) | |

Second shift (2026-11-27):
- terrain: `import box --terrain --apply --multi parent` over the three F1 boxes (farmland floors and heights);
- F2 placements, each a box around the 377 patch with terrain: hops 8173 (40,48 local 13-18,30-35), 8174 (43,52
  56-61,6-11), 8175 (50,51 26-32,48-54), 8176 (41,55 39-46,2-9); bushes 7577 (49,52 43-47,27-31), 7578 (45,50
  58-62,19-23), 7580 (40,50 55-59,23-27); trees 8388 (45,53 53-57,43-47), 8389 (46,52 57-61,42-46), 8390 (50,54
  26-30,0-4), 8391 (49,50 54-58,28-32); fruit trees 7962 (38,53 41-45,51-55), 7963 (38,49 55-59,41-45), 7964 (43,50
  10-14,10-14), 7965 (44,53 42-46,39-43). Children came with the boxes. No scripts use them yet.
- the tool leprechaun's store: rebuilt as `farming_tools.if` from 377 interface 15614 (the importer's `show interface`
  now prints child positions, CS1 scripts, fonts and colours).

Still needed (F2): hops, bush, tree and fruit-tree parents and children, saplings, plant pots, the tree
gardeners; the Farming skill icon is
`staticons2_377` frame 2 (already in content rsarmy, used by the stats-18-19 work).
