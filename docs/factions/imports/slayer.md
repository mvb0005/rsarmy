# Slayer: later-cache assets (rev 377)

Imported on content branch `slayer` with `bots/tools/cache_import.py` (2026-11-27):
| asset | later id | our name | note |
|---|---|---|---|
| Vannaka | npc 1597 | `npc377_1597` | models, heads, ready anim `seq377_2561`, animset 83 |
| Turael | npc 70 | `npc377_70` | models 174, 179, 208, 251, 274, 317, 3379, 555, heads 48, 83 (185 shared with Vannaka); anims reuse ours (`human_staffready`, `human_halberdwalk_*`) |
| Enchanted gem | obj 4155 | `obj377_4155` | reuses our `inv_gem` model; wear model `mdl377_516` |
| Broad arrows | obj 4160 (+ stack variants 4172-4175) | `obj377_4160`, `obj377_4172`..`4175` | models 5049-5053; the reward shop's Buy item |
| (unused) | model 2586 | `mdl377_2586` | imported before the obj import showed the model is ours (`inv_gem`); safe to drop at a reindex |
| skill icons | sprite staticons2 frames 1,2 | `staticons2_377` | already on content `rsarmy` (proof import); the stats-18-19 cell still uses our `staticons2,1` (the same skull) |

**Hand-added lines** (an `import --force` would wipe them; re-add after any re-import):
- `scripts/_import/r377/configs/npc/npc377_1597.npc`: `wanderrange=0`, `maxrange=2`, `moverestrict=nomove`, the shop params.
- `scripts/_import/r377/configs/npc/npc377_70.npc`: `wanderrange=0`, `maxrange=2`, `moverestrict=nomove`, the shop params.
- `scripts/_import/r377/configs/obj/obj377_4160.obj`: `wearpos=quiver`, `weight=0g`, `tradeable=no`, `category=arrows`,
  `param=rangebonus,28`, `param=levelrequire,50`, `param=proj_launch/proj_travel` (mithril's).
- `scripts/_import/r377/configs/obj/obj377_4155.obj`: `cost=1`, `iop2=Check`, `iop5=Drop` (rev 377's gem has Activate only; Check is the later game's).

**Spawn lines (ours, not imported; numeric npc ids move when the orchestrator renumbers):** `maps/m45_55.jm2`
`0 51 16: 1362` (Turael, 2931,3536), `maps/m48_54.jm2` `0 38 56: 1360` (Krystilia), `maps/m49_154.jm2` (Vannaka).

**Not in any RS2 cache:** Krystilia (OSRS, 2013): a stand-in from 274 kits in `scripts/skill_slayer/configs/slayer.npc`;
Larran's key (OSRS, 2019): `larrans_key` in `scripts/skill_slayer/configs/slayer.obj`, our `inv_key` recoloured (obj id
3900 on content `slayer`; the importer's rebase-ids moves it with the imported objs).

**For the tiers:** 1596 Mazchna, 1598 Chaeldar, 1599 Duradel; Slayer monsters and equipment ids are in
`docs/factions/CACHE-IMPORT.md` ("Slayer" row). The Slayer level-up jingles are among the unidentified 377 midis 346-646.
