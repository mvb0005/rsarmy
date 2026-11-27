# Lore and outfits

Status (2026-11-26): draft for the user's review. The lore is the Chronicler's canon: chapters may add to it, but
they don't contradict it. The outfits are a plan. Every item listed exists in our rev-274 content, and its source is
named. Sources marked *verify* still need a check in `server/content/scripts` before a bot job depends on them.

## The world so far
**The Muster.** Before there were factions, there was an army: a few hundred hands working the same banks, altars and
trees, fed by one Quartermaster's desk. It worked, but it belonged to no one. **The Architect** is the account that
drew the lines. On the night of the Muster, at the Edgeville bank, it split the army along the work each part already
did, gave each part a seat, a creed and a leader, and promised them one thing: *what you accomplish, you keep.*

The Architect has no house of its own. It holds the treasury (the tithes), hands out recruits, grants charters for
new works, and names champions. It speaks rarely, through the leaders. Nobody has seen it fight.

**Why the Wilderness.** The south is full. Every rock, tree and altar has a queue. The north is empty and dangerous,
and that is the point: each leader chose to build a house past the ditch, where land can still be claimed and the
houses can only be held by people willing to hold them. The Architect allowed it on one condition: the Ditch Exchange
stays neutral ground.

## Season 1
Season 1 is told on the map as it stands. The houses past the ditch are oaths and plans: each leader has chosen the
ground and speaks of it, but nobody stands in a Wilderness hall yet. Building them is Season 2. Until then each house
works from its old seat. It proves itself by volume, meaning how much of its craft it does, and by supply, meaning
whether every house that needed something got it. The Architect's first edict reads: *no one goes without.*

## The houses and their leaders
**The Ninth Altar · Runelord · The Ninth Sanctum.** Runelord was a Wizards' Tower apprentice, failed for asking
where essence comes from. The maps show eight altars. He swears a ninth lies sealed under the Wilderness, buried when
the old wars ended, and he treats every rune the Altar crafts as one more step of the dig. The Sanctum sits on the
ruined chaos chapel where he first felt the pull. *Open thread for the Chronicler:* the Altar keeps finding hints:
strange talismans and a rune that won't stack. None of it is proven.
*His oath.* Runelord is **sworn to continue crafting**. He doesn't leave the altar, not even for a council. Two of
his bank ferries, **Mae Grit and Ike Bloodstn, the Voices of the Altar**, attend in his stead. He weighs in at most
once per council, a single short line said from the altar, and a Voice repeats it: *"From the altar, Runelord says:
..."* Because he almost never speaks, when he does it matters.

**The Falador Charter · Ada Smith · The Ditch Exchange.** A clerk at the Falador bank who noticed the vault only
balanced on the days she worked. She left with the ledger and wrote the Charter on its back pages: *no kit unissued, no
order unfilled.* The Charter feeds every other house, and she never lets them forget it. The Exchange is the one floor
in the north where no blade is drawn. It is also where she learns what everyone needs.

**The Greenwardens · Lux Carter · The Ashgrove.** The last fletcher in Seers' who still cut by hand when the guild
sold the yews. He walked north with a knife and a sack of shafts, and found the Wilderness forests dead but not gone.
Every log cut in the south pays for a sapling in the north. The Wardens owe no one, buy as little as they can, and
quietly arm every archer in the other houses.

**The Iron Oath · Ned Steel (leader), Ada Steel (founder) · The Oathkeep.** Ada Steel swore the first Oath on a cold
anvil in Edgeville: *never retreat, never leave a sworn behind.* Twenty-one have sworn after her. She learned to flick
prayers by losing, one tick at a time, and teaches it the same way. The Oath's own law is that **its strongest sworn
leads it**, and that is now Ned Steel (combat 73, the highest of the twenty). Ada swore him in herself, and she still
swears every recruit. If anyone passes Ned, the Oath changes hands. The Oathkeep is where the Oath is sworn and where
its dead are counted. One name on its wall is struck through.

**The Unbanked · Oathbreaker · Rogues' Hold.** The second to swear the Oath and the first to break it. He left a
sworn behind to carry out a chest no one else could lift, and the Oath struck his name. The Wilderness took him in.
The Unbanked keep no bank and drop whatever they carry when they fall. Only Oathbreaker holds a key: his clanmates
trade him their plunder and he banks it, so the clan's whole fortune sits under one name. He trades with the other
houses only at the Ditch Exchange, always with his hood up.

## How the houses stand with each other
| | Ninth Altar | Charter | Greenwardens | Iron Oath | Unbanked |
|---|---|---|---|---|---|
| **Ninth Altar** | | buys coin, clay, food | barely speak | trusts with escorts | fears |
| **Charter** | its best customer | | respects, can't tax | its biggest debtor | trades with, through Oathbreaker only |
| **Greenwardens** | indifferent | wary | | arms them | ignores |
| **Iron Oath** | protects | resents the debt | grateful | | blood feud |
| **Unbanked** | raids its runners | pays at the Exchange | leaves alone | hunts them | |

That gives five standing tensions for chapters: the Oath's debt to the Charter, the Oath's feud with Oathbreaker, the
Unbanked raiding the Altar's runners, the Wardens' refusal to pay the Charter's tithe, and the secret of the ninth altar.

## Outfits
**The rule (user, 2026-11-26): everything is earned in game, naturally.** No `::give`, no shop the bots wouldn't
otherwise use, and no server change to hand out gear. The houses outfit each other. Most kits need another faction's
work, so every uniform is also a trade route. Each kit has three tiers:
- **Sworn:** the uniform every member earns early. Cheap, light, and no high requirements.
- **Proven:** for members past the house's milestone (see the rewards table in the charter). It takes cross-house work.
- **Regalia:** the leader's own look. It's unique, and each piece is a story the Chronicler can tell.

Capes carry the colour: purple, blue, green, red and black, all from cape dyeing (`scripts/skill_crafting/scripts/dye_cape/`).
The dyes come from Aggie in Draynor, and the Charter gathers the dye ingredients.

### The Ninth Altar: purple
| tier | pieces | source | who supplies |
|---|---|---|---|
| Sworn | purple cape, blue wizard hat, wizard boots | cape dyed purple (red + blue dye); hat and boots *verify* (wizard drops / shop) | Charter: redberries, woad leaves, onions and coin for dyes |
| Proven | mystic air staff | a battlestaff (shop, coin) plus an air orb the Altar charges itself (*verify* the recipe) | Charter: coin for battlestaffs |
| Regalia (Runelord) | black wizard hat, black robe top and bottom, purple cape, mystic air staff | black robes and hat from dark wizards (*verify* the drop) | Iron Oath: kills the dark wizards and trades him the set |

### The Falador Charter: blue
| tier | pieces | source | who supplies |
|---|---|---|---|
| Sworn | blue cape, leather gloves, leather boots | cape dyed blue; leather from cowhide tanned and crafted | Greenwardens: leatherwork, which the Charter pays for |
| Proven | steel full helm and steel kiteshield, smithed in house | Charter smiths, Ardougne hub bars | itself |
| Regalia (Ada Smith) | adamant platebody she smiths herself, gold-trimmed adamant kiteshield, blue cape | the platebody smithed (Smithing 88, a long goal); the trimmed kiteshield from a treasure trail reward (`game_trail`, *verify* the tier) | Iron Oath: escorts for clue steps in the Wilderness |

### The Greenwardens: green
| tier | pieces | source | who supplies |
|---|---|---|---|
| Sworn | green cape, leather cowl, leather body, leather chaps, leather vambraces | cape dyed green; leather crafted in house | itself (cows) and the Charter (thread, needles) |
| Proven | green dragonhide body, chaps and vambraces, plus a yew longbow they cut and string | green d'hide crafted (Crafting 57+) from green dragon hides in the Wilderness | Iron Oath kills the dragons; the Unbanked sell hides through Oathbreaker |
| Regalia (Lux Carter) | Robin Hood hat, green cape, green d'hide set, yew longbow | Robin Hood hat from a hard treasure trail (`trail_clue_hard_reward.rs2`) | the whole house hunts clues for him |

### The Iron Oath: red
| tier | pieces | source | who supplies |
|---|---|---|---|
| Sworn | red cape, steel full helm, steel kiteshield, steel scimitar | cape dyed red; steel from Charter smiths (supply group already delivers scimitars) | Charter |
| Proven | black platebody, black platelegs, holy symbol | black armour *verify* (shop); holy symbol crafted from silver | Charter: coin and silver bars |
| Regalia (the leader, now Ned Steel) | rune platebody, anti-dragon shield, red cape, dragon longsword | rune platebody from Oziach after Dragon Slayer (`quest_dragon`); anti-dragon shield from Dragon Slayer; dragon longsword from the Lost City quest (`quest_zanaris`, *verify* the shop) | Charter funds; the whole Oath runs Dragon Slayer with her |

### The Unbanked: black
| tier | pieces | source | who supplies |
|---|---|---|---|
| Sworn | black cape, highwayman mask, leather body | cape dyed black (*verify* a black dye exists, else the black cape from a drop or shop); highwayman mask from an easy treasure trail; leather crafted | the Exchange, through Oathbreaker |
| Proven | black d'hide vambraces, a poisoned dragon dagger | the vambraces crafted from black dragon hides (deep Wilderness); dragon dagger(p) after Lost City (*verify*) | they take the hides themselves; Oathbreaker banks them |
| Regalia (Oathbreaker) | highwayman mask, black cape, black d'hide body, dragon dagger(p), and an Oath steel kiteshield with the paint scraped off | the d'hide body crafted from hides the clan brings him; the kiteshield is his old Oath issue | himself, and the clan's loot |

The Unbanked rule holds even for gear: what a member wears is all they own. They gear up cheap on purpose and wear
their real wealth only after Oathbreaker hands it back.

## Automation plan
- **One goal, not a new job.** "Wear kit X" is a goal for the item planner (toolkit slice 3, `swarm::errand`). For each
  missing piece the planner finds its source (gather, craft, buy, quest or trade from a house desk), then equips it. A
  bot works toward its tier when its main job is idle or blocked. It never overrides the job.
- **House desks supply the kits.** The pattern already exists: the Quartermaster hands out kits, and the Buyer and
  supply group deliver scimitars to the Steels. Each house gets an outfitter desk at its seat, stocked by the
  houses that make the pieces. Bank-to-bank moves, and couriers between houses.
- **Kits as data.** Each Faction gets a `spec.outfit` with tiers → slots → item ids, and the planner reads it. Changing
  a uniform is then a `kubectl edit`.
- **Proof.** The exit for the first kit is that every member of one house wears its Sworn kit, earned in game, and the
  tick at that count is quoted. The look is checked in the spectate dashboard.
- **Order.** Sworn kits first, all five houses, because they need only capes, dye and leather. They teach the
  cross-house trade routes the higher tiers depend on. The regalia are long goals and good chapter material.
