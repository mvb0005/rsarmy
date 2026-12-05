//! Content ids (server/content/pack/*.pack, rev 274 @ content rsarmy). Verified 2026-11-14.
// objs
pub const AIR_TALISMAN: u16 = 1438;
pub const RESEARCH_PACKAGE: u16 = 290;
pub const RESEARCH_NOTES: u16 = 291;
pub const ESSENCE: u16 = 1436; // blankrune
pub const AIR_RUNE: u16 = 556;
pub const BODY_RUNE: u16 = 559; // bodyrune
pub const BODY_TALISMAN: u16 = 1446;
/// Falador west bank: in front of the booths, and the booth (farm fighters bank their loot here)
pub const FAL_WEST_BANK: (i32, i32) = (2946, 3368);
pub const FAL_WEST_BOOTH: (u16, i32, i32) = (LOC_BANK_BOOTH, 2946, 3367);
pub const NATURE_TALISMAN: u16 = 1462; // nature_talisman (runecraft.obj)
pub const NATURE_RUNE: u16 = 561; // naturerune
pub const CERT_BODY_TALISMAN: u16 = 1447; // noted body talisman (deposit un-notes it)
// the elemental altars (obj.pack; notes are obj + 1)
pub const FIRE_RUNE: u16 = 554; // firerune
pub const WATER_RUNE: u16 = 555; // waterrune
pub const EARTH_RUNE: u16 = 557; // earthrune
pub const EARTH_TALISMAN: u16 = 1440;
pub const FIRE_TALISMAN: u16 = 1442;
pub const WATER_TALISMAN: u16 = 1444;
pub const BRONZE_PICKAXE: u16 = 1265;
pub const COINS: u16 = 995;
pub const NPC_GENERAL_STORE: u16 = 520; // generalshopkeeper1, Lumbridge (3209,3247)
pub const NPC_BOB: u16 = 519;           // Bob's Brilliant Axes (3232,3203): stock slot 0 = bronze_pickaxe
pub const IF_SHOP: u16 = 3824;          // shop_template
pub const COM_SHOP_INV: u16 = 3900;     // shop_template:inv  (INV_BUTTON2 = buy 1)
pub const COM_SHOP_SIDE_INV: u16 = 3823;
pub const LOC_BANK_BOOTH_DRAYNOR: (u16, i32, i32) = (2213, 3091, 3243); // op2 = bank
pub const IF_BANK: u16 = 5292;          // bank_main
pub const COM_BANK_SIDE_INV: u16 = 2006; // bank_side:inv (INV_BUTTON4 = deposit all)
pub const COM_BANK_NOTE: u16 = 5386;     // bank_main:com_93 (withdraw as note)
pub const ESSENCE_NOTE: u16 = 1437;     // cert_blankrune
pub const LOC_BANK_BOOTH: u16 = 2213;
pub const COM_BANK_INV: u16 = 5382;     // bank_main:inv (INV_BUTTON4 = withdraw all) // shop_template_side:inv (INV_BUTTON2 = sell 1)
// npcs
pub const NPC_GUIDE: u16 = 945;
pub const NPC_DUKE: u16 = 741;
pub const NPC_SEDRIDOR: u16 = 300; // head_wizard
pub const NPC_AUBURY: u16 = 553;
// locs (id, x, z)
pub const LOC_CASTLE_STAIRS: (u16, i32, i32) = (1738, 3204, 3207); // L0 op1 Climb-up → L1 (3205,3209)
pub const LOC_CASTLE_STAIRS_MID: (u16, i32, i32) = (1739, 3204, 3207); // L1 op3 Climb-down → L0 (3205,3209)
pub const LOC_TOWER_LADDERTOP: (u16, i32, i32) = (2147, 3104, 3162); // op1 Climb-down → (3104,9576)
pub const LOC_BASEMENT_LADDER: (u16, i32, i32) = (2148, 3103, 9576); // op1 Climb-up → (3105,3162)
pub const LOC_AIR_RUINS: (u16, i32, i32) = (2452, 2984, 3291); // OPLOCU air talisman → (2841,4830)
pub const LOC_AIR_ALTAR: (u16, i32, i32) = (2478, 2843, 4833); // op1 Craft-rune
pub const LOC_AIR_EXIT_PORTAL: (u16, i32, i32) = (2465, 2841, 4828); // op1 → (2983,3288)
pub const LOC_ESSENCE_ROCK: u16 = 2491; // 5x5, op1 Mine (auto-continues)
pub const ESSENCE_ROCKS: [(i32, i32); 4] = [(2891, 4847), (2893, 4812), (2925, 4848), (2927, 4814)];
pub const LOC_MINE_PORTAL: u16 = 2492; // op1 → near Sedridor (3106,9572)
pub const MINE_PORTALS: [(i32, i32); 4] = [(2885, 4850), (2889, 4813), (2932, 4854), (2933, 4815)];
// interfaces / components
pub const COM_INVENTORY: u16 = 3214;
pub const COM_WORN: u16 = 1688;       // wornitems:wear (interface.pack)
pub const COM_PLAYER_KIT_ACCEPT: u16 = 3651;
pub const COM_LOGOUT: u16 = 2458;
pub const IF_TRADEMAIN: u16 = 3323;
pub const IF_TRADECONFIRM: u16 = 3443;
pub const COM_TRADESIDE_INV: u16 = 3322;
pub const COM_TRADEMAIN_INV: u16 = 3415;
pub const COM_TRADEMAIN_OTHERINV: u16 = 3416;
pub const COM_TRADEMAIN_ACCEPT: u16 = 3420;
pub const COM_TRADECONFIRM_ACCEPT: u16 = 3546;
/// (chat interface id, option component ids) for p_choiceN / @multiN
/// multiN chat interfaces → their option components (pack/interface.pack: multiN:com_1..N). multi5 (2492) added
/// 2026-11-18: Aggie's p_choice5 read as no menu, so a Dialog "continued" into her dye branch.
pub const MULTI: [(u16, &[u16]); 4] = [(2459, &[2461, 2462]), (2469, &[2471, 2472, 2473]), (2480, &[2482, 2483, 2484, 2485]), (2492, &[2494, 2495, 2496, 2497, 2498])];
// stats
pub const STAT_MINING: u8 = 14;
pub const STAT_RUNECRAFT: u8 = 20;
pub const SHRIMPS: u16 = 315; // cooked shrimps (survive::FOOD; crafter2 tests)
