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

Still needed (F2 / interface): hops, bush, tree and fruit-tree parents and children, saplings, plant pots, the tree
gardeners; the tool leprechaun's interface (inspect-only in the importer: rebuild as .if); the Farming skill icon is
`staticons2_377` frame 2 (already in content rsarmy, used by the stats-18-19 work).
