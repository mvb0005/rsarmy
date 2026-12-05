//! Slayer for the Iron Oath (docs/factions/features/slayer.md, "Season 1 scope"): a mode of the Steels' fighter loop
//! (farm.rs), not a job beside it. A Slayer Steel gets a task from a master, fights it in the pen that serves the task
//! (`pen`, which `farm::pen_of` asks first), and goes back for a new one when the game says the task is done.
//! It learns everything as a player does: the master's line ("Your new task is to kill N X."), the enchanted gem's
//! Check ("You're assigned to kill X[ in the Wilderness]; only N more to go."), and the completion message ("...;
//! return to a Slayer master."). It never reads a varp (the Slayer varps aren't transmitted anyway).
//!
//! A task it can't work (no proven pen, two deaths on it, or no safe route) goes to Turael in Burthorpe, who replaces
//! another master's task with one of his own as the real one does (resetting that master's streak), unless it is a task
//! he would give himself. Every task that can't go to him has a proven pen (`tests::every_task_has_a_way_out`), so a
//! Slayer Steel never holds a task it can neither work nor hand back.
//! Control (rcarmy control file): "slayer": ["Ned Steel", ...] or "slayer": N (the first N fighters by name).
//! TEST WORLDS ONLY (cheats; refused on port 43594): "slayer_test": true shrinks each new task's count to 3
//! (`::setvar slayer_count 3`) so several tasks fit in a test run; "slayer_probe": {"Name": [task ids]} pins those
//! tasks one after another (`::setvar slayer_task`, count 3) to prove their pens. The bot still reads every task and
//! count from the game (the master's line, the gem's Check), never from a varp.
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use parking_lot::Mutex;
use std::time::{Duration, Instant};

use crate::exec::{Action, Cond};
use crate::farm::{Pen, BONES, BIG_BONES};
use crate::webwalk::render::Goal;
use crate::world::World;

/// content ids (server/content `slayer`): they move when the orchestrator merges other owners' pack lines
pub const VANNAKA: u16 = 1382; // npc377_1597, imported
pub const KRYSTILIA: u16 = 1381;
pub const GEM: u16 = 4293; // obj377_4155, imported
pub const TURAEL: u16 = 1383; // npc377_70, imported
pub const LARRANS_KEY: u16 = 4299; // ours (OSRS-only): Krystilia's Wilderness task drop; picked up and banked (farm.rs)
pub const BROAD_ARROWS: u16 = 4294; // obj377_4160, imported: the reward shop's (bots don't buy yet)
/// the reward shop's Cancel price [SR]
pub const SKIP_POINTS: u32 = 30;
/// where a bot stands to talk: Vannaka at 3146,9913 (Edgeville Dungeon), Krystilia at 3110,3512 (Edgeville guardhouse)
pub const VANNAKA_AT: (i32, i32) = (3146, 9912);
pub const KRYSTILIA_AT: (i32, i32) = (3110, 3513);
/// Turael stands at 2931,3536 in his Burthorpe house (door at 2929,3536); a bot talks from inside
pub const TURAEL_AT: (i32, i32) = (2931, 3537);

/// Turael's Season 1 table (content slayer.dbrow, master 3): the tasks he can give, so the tasks he won't change [T]
pub const TURAEL_TASKS: &[&str] = &["bats", "bears", "birds", "cows", "dogs", "dwarves", "ghosts", "goblins", "monkeys", "rats",
    "scorpions", "skeletons", "spiders", "wolves", "zombies"];
/// Vannaka's and Krystilia's Season 1 tables (content slayer.dbrow, masters 1 and 2)
pub const VANNAKA_TASKS: &[&str] = &["hill giants", "hobgoblins", "ice warriors", "ice giants", "moss giants", "ogres", "lesser demons", "trolls", "fire giants"];
pub const KRYSTILIA_TASKS: &[&str] = &["bandits", "bears", "black demons", "black dragons", "black knights", "chaos druids", "dark warriors",
    "earth warriors", "fire giants", "greater demons", "green dragons", "hill giants", "ice giants", "ice warriors", "lesser demons",
    "magic axes", "moss giants", "pirates", "rogues", "scorpions", "skeletons", "spiders", "zombies"];

/// Krystilia's low-Wilderness pens near Edgeville (spawn clusters from the content's jm2 NPC sections; webwalk from
/// Edgeville bank 23-58 s, risk 0, 2026-11-27). No food: their monsters are level 13-25 and a Slayer Steel is 60+.
pub const WILD_SKELETONS: Pen = Pen { name: "wild skeletons", npcs: &[90, 92], zone: (3005, 3581, 3028, 3605), camp: (3016, 3593), loot: 0, cap: 8,
    bones: BONES, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
pub const WILD_ZOMBIES: Pen = Pen { name: "wild zombies", npcs: &[74, 75], zone: (3149, 3655, 3185, 3689), camp: (3168, 3674), loot: 0, cap: 8,
    bones: BONES, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
pub const WILD_SCORPIONS: Pen = Pen { name: "wild scorpions", npcs: &[107], zone: (3022, 3552, 3065, 3584), camp: (3044, 3570), loot: 0, cap: 8,
    bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
const _: u16 = BIG_BONES;

/// The other task sites: generated from the content's jm2 NPC spawns (the largest cluster a bot can walk to; webwalk
/// from Edgeville bank, 2026-11-27), each run by a pinned probe (PROVEN). No pen, so a bot hands the task to Turael (none
/// is on his list): fire giants (Krystilia's only in the deep-Wilderness dungeon, risk over the cap; Vannaka's
/// Waterfall dungeon has no route), earth warriors, magic axes, pirates, black dragons (no route: locked doors, the
/// pirates' and axe huts, the deep dungeon), black demons (Edgeville Dungeon, level 172: route risk 210), greater
/// demons (no reachable Wilderness spawn), green dragons (no anti-dragon shield), trolls (Death Plateau: Steel-stat
/// probes died 3 times unarmoured and again in adamant before 3 kills), kalphite (not on the tables: no lair route).
/// ice giants (Vannaka): 9 spawns of icegiant
pub const V_ICE_GIANTS: Pen = Pen { name: "slayer ice giants", npcs: &[111], zone: (2945, 3887, 2980, 3958), camp: (2953, 3902), loot: 0, cap: 4, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// ice warriors (Vannaka): 26 spawns of icewarrior
pub const V_ICE_WARRIORS: Pen = Pen { name: "slayer ice warriors", npcs: &[125], zone: (2943, 3855, 2986, 3955), camp: (2954, 3900), loot: 0, cap: 13, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// lesser demons (Vannaka): 4 spawns of lesser_demon
pub const V_LESSER_DEMONS: Pen = Pen { name: "slayer lesser demons", npcs: &[82], zone: (3012, 3843, 3019, 3854), camp: (3015, 3849), loot: 0, cap: 2, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// moss giants (Vannaka): 4 spawns of mossgiant
pub const V_MOSS_GIANTS: Pen = Pen { name: "slayer moss giants", npcs: &[112], zone: (2547, 3399, 2558, 3411), camp: (2554, 3407), loot: 0, cap: 2, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// ogres (Vannaka): 5 spawns of ogre
pub const V_OGRES: Pen = Pen { name: "slayer ogres", npcs: &[114], zone: (2494, 3087, 2505, 3099), camp: (2500, 3092), loot: 0, cap: 2, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// bandits (Krystilia): 10 spawns of brawling_bandit, guard_bandit
pub const K_BANDITS: Pen = Pen { name: "slayer bandits wild", npcs: &[195, 196], zone: (3027, 3658, 3042, 3707), camp: (3036, 3684), loot: 0, cap: 5, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// bears (Krystilia): 3 spawns of brownbear
pub const K_BEARS: Pen = Pen { name: "slayer bears wild", npcs: &[105], zone: (3097, 3592, 3109, 3610), camp: (3100, 3602), loot: 0, cap: 2, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// black knights (Krystilia): 5 spawns of aggressive_black_knight
pub const K_BLACK_KNIGHTS: Pen = Pen { name: "slayer black knights wild", npcs: &[179], zone: (3021, 3840, 3060, 3858), camp: (3030, 3845), loot: 0, cap: 2, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// dark warriors (Krystilia): 7 spawns of dark_warrior
pub const K_DARK_WARRIORS: Pen = Pen { name: "slayer dark warriors wild", npcs: &[192], zone: (3020, 3622, 3038, 3641), camp: (3030, 3632), loot: 0, cap: 3, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// hill giants (Krystilia): 2 spawns of giant
pub const K_HILL_GIANTS: Pen = Pen { name: "slayer hill giants wild", npcs: &[117], zone: (3298, 3647, 3310, 3663), camp: (3304, 3655), loot: 0, cap: 2, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// moss giants (Krystilia): 3 spawns of mossgiant
pub const K_MOSS_GIANTS: Pen = Pen { name: "slayer moss giants wild", npcs: &[112], zone: (3137, 3803, 3143, 3828), camp: (3140, 3818), loot: 0, cap: 2, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// rogues (Krystilia): 10 spawns of rogue
pub const K_ROGUES: Pen = Pen { name: "slayer rogues wild", npcs: &[187], zone: (3274, 3922, 3294, 3941), camp: (3284, 3931), loot: 0, cap: 5, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// ice giants (Krystilia): 9 spawns of icegiant
pub const K_ICE_GIANTS: Pen = Pen { name: "slayer ice giants wild", npcs: &[111], zone: (2945, 3887, 2980, 3958), camp: (2953, 3902), loot: 0, cap: 4, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// ice warriors (Krystilia): 26 spawns of icewarrior
pub const K_ICE_WARRIORS: Pen = Pen { name: "slayer ice warriors wild", npcs: &[125], zone: (2943, 3855, 2986, 3955), camp: (2954, 3900), loot: 0, cap: 13, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// lesser demons (Krystilia): 4 spawns of lesser_demon
pub const K_LESSER_DEMONS: Pen = Pen { name: "slayer lesser demons wild", npcs: &[82], zone: (3012, 3843, 3019, 3854), camp: (3015, 3849), loot: 0, cap: 2, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };

/// Turael's task sites (his Season 1 table; spawn clusters from the content's jm2 NPC sections, routed from Edgeville
/// bank with a Steel's caps, 2026-11-27). Any master but Krystilia counts a kill anywhere, so his skeletons, zombies,
/// scorpions and bears use the Wilderness pens above, his birds and goblins farm.rs's pens.
/// spiders (Turael and Krystilia): 11 spawns of giantspider1/spider at Wilderness level 20-22 (96 ticks, risk 0)
pub const LOW_WILD_SPIDERS: Pen = Pen { name: "slayer spiders low wild", npcs: &[59, 61], zone: (2979, 3674, 2996, 3695), camp: (2989, 3684), loot: 0, cap: 5, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// cows (Turael): the Lumbridge east field inside its fence (7 spawns; farm::COWS's zone also takes the strip west of the
/// fence, where a Slayer Steel stood "I can't reach that!" at every cow, 2026-11-27; x 3254+ keeps the strip 5+ tiles out, so a
/// bot there takes a webwalk trip through the gate, not farm's plain walk to the camp)
pub const T_COWS: Pen = Pen { name: "slayer cows", npcs: &[81, 397], zone: (3254, 3255, 3266, 3300), camp: (3257, 3284), loot: 0, cap: 4, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// bats (Turael): 8 spawns of small_bat north-east of Varrock (140 ticks, risk 0)
pub const T_BATS: Pen = Pen { name: "slayer bats", npcs: &[412], zone: (3338, 3475, 3373, 3500), camp: (3353, 3489), loot: 0, cap: 4, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// dogs (Turael): 4 spawns of guarddog in East Ardougne (457 ticks, 60 coins of fares, risk 9)
pub const T_DOGS: Pen = Pen { name: "slayer guard dogs", npcs: &[99], zone: (2620, 3312, 2649, 3330), camp: (2641, 3320), loot: 0, cap: 2, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// dwarves (Turael): 6 spawns of dwarf_normal at Ice Mountain, north of Falador (78 ticks, risk 0)
pub const T_DWARVES: Pen = Pen { name: "slayer dwarves", npcs: &[118], zone: (2995, 3432, 3032, 3456), camp: (3015, 3445), loot: 0, cap: 3, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// ghosts (Turael): 6 spawns at the Wilderness ruins, level 17-18 (112 ticks, risk 0)
pub const T_GHOSTS: Pen = Pen { name: "slayer ghosts wild", npcs: &[103], zone: (3269, 3647, 3293, 3667), camp: (3282, 3662), loot: 0, cap: 3, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// monkeys (Turael): 7 spawns on Karamja by the Musa Point dock (538 ticks, 30 coins: the boat; risk 12)
pub const T_MONKEYS: Pen = Pen { name: "slayer monkeys", npcs: &[132], zone: (2890, 3070, 2912, 3087), camp: (2902, 3080), loot: 0, cap: 3, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// rats (Turael): 23 spawns of rat/giantrat in the Lumbridge swamp (204 ticks, risk 0)
pub const T_RATS: Pen = Pen { name: "slayer rats", npcs: &[47, 86, 87], zone: (3188, 3169, 3218, 3212), camp: (3205, 3203), loot: 0, cap: 8, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };
/// wolves (Turael): 11 spawns on White Wolf Mountain (290 ticks, risk 37)
pub const T_WOLVES: Pen = Pen { name: "slayer white wolves", npcs: &[96, 97, 142], zone: (2828, 3492, 2868, 3518), camp: (2839, 3507), loot: 0, cap: 5, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };

/// chaos druids (Krystilia): 11 spawns in the Edgeville Dungeon's Wilderness part, past the gate (69 ticks, risk 0)
/// (farm::in_dungeon covers it, so recovery doesn't read the bot as lost)
pub const K_CHAOS_DRUIDS: Pen = Pen { name: "slayer chaos druids wild", npcs: &[181], zone: (3100, 9922, 3118, 9946), camp: (3110, 9936), loot: 0, cap: 5, bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: crate::farm::NO_UNDER };

/// the pens a Slayer Steel has worked end to end on tw-slayer: the first five by slayertest's unattended run, the rest by
/// pinned probes (rcarmy "slayer_probe", 3 kills each, a Steel-stat account with adamant, 2026-11-27; times and deaths
/// in docs/factions/features/slayer.md, "Pens")
pub const PROVEN: &[&str] = &["giants", "hobgoblins", "wild skeletons", "wild zombies", "wild scorpions",
    "slayer bears wild", "slayer dark warriors wild", "slayer chaos druids wild", "slayer bandits wild", "slayer spiders low wild",
    "slayer black knights wild", "slayer hill giants wild", "slayer ogres", "slayer moss giants",
    "slayer rogues wild", "slayer ice warriors wild", "slayer ice giants", "slayer ice giants wild", "slayer ice warriors", "slayer lesser demons", "slayer lesser demons wild", "slayer moss giants wild",
    "slayer bats", "chickens", "slayer dwarves", "slayer ghosts wild", "slayer white wolves", "slayer cows", "goblins",
    "slayer rats", "slayer guard dogs", "slayer monkeys"];
/// (task name as the game prints it, Krystilia's task?, the pen). Tasks without a row are worked from the fighter's
/// usual pen (no credit) until a pen is added.
pub const PENS: &[(&str, bool, &Pen)] = &[
    ("hill giants", false, &crate::farm::GIANTS),
    ("hobgoblins", false, &crate::farm::HOBGOBLINS),
    ("skeletons", true, &WILD_SKELETONS),
    ("zombies", true, &WILD_ZOMBIES),
    ("scorpions", true, &WILD_SCORPIONS),
    ("ice giants", false, &V_ICE_GIANTS),
    ("ice warriors", false, &V_ICE_WARRIORS),
    ("lesser demons", false, &V_LESSER_DEMONS),
    ("moss giants", false, &V_MOSS_GIANTS),
    ("ogres", false, &V_OGRES),
    ("bandits", true, &K_BANDITS),
    ("bears", true, &K_BEARS),
    ("black knights", true, &K_BLACK_KNIGHTS),
    ("dark warriors", true, &K_DARK_WARRIORS),
    ("hill giants", true, &K_HILL_GIANTS),
    ("moss giants", true, &K_MOSS_GIANTS),
    ("rogues", true, &K_ROGUES),
    ("spiders", true, &LOW_WILD_SPIDERS),
    ("ice giants", true, &K_ICE_GIANTS),
    ("ice warriors", true, &K_ICE_WARRIORS),
    ("lesser demons", true, &K_LESSER_DEMONS),
    ("chaos druids", true, &K_CHAOS_DRUIDS),
    ("bats", false, &T_BATS),
    ("bears", false, &K_BEARS),
    ("birds", false, &crate::farm::CHICKENS),
    ("cows", false, &T_COWS),
    ("dogs", false, &T_DOGS),
    ("dwarves", false, &T_DWARVES),
    ("ghosts", false, &T_GHOSTS),
    ("goblins", false, &crate::farm::GOBLINS),
    ("monkeys", false, &T_MONKEYS),
    ("rats", false, &T_RATS),
    ("scorpions", false, &WILD_SCORPIONS),
    ("skeletons", false, &WILD_SKELETONS),
    ("spiders", false, &LOW_WILD_SPIDERS),
    ("wolves", false, &T_WOLVES),
    ("zombies", false, &WILD_ZOMBIES),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Task { pub name: String, pub left: u32, pub wild: bool }

/// deaths on one task before the bot hands it to Turael (when he takes it); deaths are fine, a third is a pattern
pub const SWAP_DEATHS: u32 = 2;

#[derive(Default)]
struct St { task: Option<Task>, asked: u16, check_due: bool, seq: u64, chat_seen: u64, done: Vec<(String, bool, Instant)>,
    probed: bool, last_check: Option<Instant>, xp0: Option<(u32, Instant)>, status_at: Option<Instant>, shrunk: bool,
    /// on the current task: when it was read, deaths, a "no safe path" to its pen, and whether the keep-it note was logged
    since: Option<Instant>, deaths: u32, unsafe_route: bool, kept_noted: bool,
    /// Turael visits that swapped a task, and his refusals (none by construction; STUCK if one happens)
    swaps: u32, refused: Option<Instant>, probe_at: usize, keytest_sent: bool,
    /// Slayer points as the game last said ("giving you a total of T", the rewards menu's "You have N Slayer points"),
    /// and 30-point skips spent
    points: Option<u32>, skips: u32,
    /// a skip asked for and not yet answered: the chat box keeps old lines in its other layouts (World::chat_text
    /// joins them), so the cancel and refusal lines count only while one is pending
    skip_pending: bool }

static ST: LazyLock<Mutex<HashMap<String, St>>> = LazyLock::new(Default::default);
static NAMES: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
static COUNT: LazyLock<Mutex<Option<usize>>> = LazyLock::new(Default::default);
static FIGHTERS: LazyLock<Mutex<std::collections::BTreeSet<String>>> = LazyLock::new(Default::default);
/// event lines for rcarmy's metrics stream (triage reads that, not stderr): "Name: SLAYER ..."
static EVENTS: LazyLock<Mutex<Vec<String>>> = LazyLock::new(Default::default);
/// the log line, and for the lines triage and the reports need, the event too
fn say(name: &str, msg: String, event: bool) {
    eprintln!("[rcarmy] SLAYER {name}: {msg}");
    if event { EVENTS.lock().push(format!("{name}: SLAYER {msg}")); }
}
/// rcarmy drains these into its event stream every frame (bots/tools/triage.py classes "slayer-stuck", "slayer-unsafe")
pub fn drain_events() -> Vec<String> { std::mem::take(&mut *EVENTS.lock()) }
static PROBE: LazyLock<Mutex<HashMap<String, Vec<u32>>>> = LazyLock::new(Default::default);
static TEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// TEST WORLDS ONLY: "slayer_key_test": true sets the test-only %slayer_key_test each session (Larran's key 1 in 1)
static KEYTEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PORT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

/// rcarmy's world port (the test cheats refuse 43594, world-0)
pub fn set_port(p: u16) { PORT.store(p, std::sync::atomic::Ordering::Relaxed); }
/// the control file's "slayer" (names or a count), "slayer_test" and "slayer_probe"
pub fn set_control(v: &serde_json::Value, test: &serde_json::Value, probe: &serde_json::Value, keytest: &serde_json::Value) {
    if let Some(a) = v.as_array() { *NAMES.lock() = a.iter().filter_map(|x| x.as_str().map(String::from)).collect(); *COUNT.lock() = None; }
    else if let Some(n) = v.as_u64() { NAMES.lock().clear(); *COUNT.lock() = Some(n as usize); }
    else { NAMES.lock().clear(); *COUNT.lock() = None; }
    let world0 = PORT.load(std::sync::atomic::Ordering::Relaxed) == 43594;
    TEST.store(*test == true && !world0, std::sync::atomic::Ordering::Relaxed);
    KEYTEST.store(*keytest == true && !world0, std::sync::atomic::Ordering::Relaxed);
    let mut pr = PROBE.lock();
    pr.clear();
    if !world0 { if let Some(m) = probe.as_object() {
        for (k, ids) in m { pr.insert(k.clone(), ids.as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect()).unwrap_or_default()); }
    } }
}
fn test_mode() -> bool { TEST.load(std::sync::atomic::Ordering::Relaxed) }
fn probing(name: &str) -> bool { PROBE.lock().contains_key(name) }

pub fn enabled(name: &str) -> bool {
    if NAMES.lock().contains(name) { return true; }
    let Some(n) = *COUNT.lock() else { return false };
    FIGHTERS.lock().iter().take(n).any(|f| f == name)
}

/// the pen serving a task, proven or not
pub fn pen_for_task(t: &Task) -> Option<&'static Pen> { PENS.iter().find(|(n, wild, _)| *n == t.name && *wild == t.wild).map(|(_, _, p)| *p) }
/// a task a Slayer Steel works: its pen is proven end to end
pub fn served(t: &Task) -> bool { pen_for_task(t).is_some_and(|p| PROVEN.contains(&p.name)) }
/// Turael won't change it: his own, or one he could give himself [T]
pub fn turael_keeps(t: &Task) -> bool { TURAEL_TASKS.contains(&t.name.as_str()) }

/// the pen serving this fighter's task (farm::pen_of asks this first, ahead of its deal and re-deals)
pub fn pen(name: &str) -> Option<&'static Pen> {
    if !enabled(name) { return None; }
    let st = ST.lock();
    let t = st.get(name)?.task.as_ref()?;
    pen_for_task(t)
}
pub fn task(name: &str) -> Option<Task> { ST.lock().get(name).and_then(|s| s.task.clone()) }

/// rcarmy's failed action: a "no safe path" or "no path" while on a task marks its route unsafe (a reason to see Turael)
pub fn failed(name: &str, why: &str) {
    if !enabled(name) || !(why.contains("no safe path") || why.contains("webwalk: no path")) { return; }
    let mut all = ST.lock();
    if let Some(st) = all.get_mut(name).filter(|s| s.task.is_some() && !s.unsafe_route) {
        st.unsafe_route = true;
        say(name, format!("UNSAFE route for {:?}: {why}", st.task.as_ref().map(|t| &t.name)), true);
    }
}

/// "Your new task is to kill 52 hill giants." → (52, "hill giants")
pub fn parse_assignment(text: &str) -> Option<(u32, String)> {
    let i = text.find("Your new task is to kill ")? + "Your new task is to kill ".len();
    let rest = &text[i..];
    let rest = &rest[..rest.find('.')?];
    let (n, name) = rest.split_once(' ')?;
    Some((n.parse().ok()?, name.trim().to_string()))
}
/// "You're assigned to kill hill giants in the Wilderness; only 37 more to go." → task
pub fn parse_check(m: &str) -> Option<Task> {
    let i = m.find("You're assigned to kill ")? + "You're assigned to kill ".len();
    let (what, rest) = m[i..].split_once("; only ")?;
    let left = rest.split_whitespace().next()?.parse().ok()?;
    let (name, wild) = match what.strip_suffix(" in the Wilderness") { Some(n) => (n, true), None => (what, false) };
    Some(Task { name: name.to_string(), left, wild })
}

/// "You're still hunting X; you have N to go." (Vannaka) / "You're still hunting X, you have N to go." (Turael) /
/// "You're still meant to be slaying X in the Wilderness; you have N to go..." (Krystilia) → (name, left, Krystilia's?)
/// Vannaka's and Turael's lines don't say whose task it is: `wild` is then None (keep what the bot knew).
pub fn parse_still(text: &str) -> Option<(String, u32, Option<bool>)> {
    let (what, wild) = if let Some(i) = text.rfind("You're still hunting ") { (&text[i + "You're still hunting ".len()..], None) }
        else if let Some(i) = text.rfind("You're still meant to be slaying ") { (&text[i + "You're still meant to be slaying ".len()..], Some(true)) } else { return None };
    let (name, rest) = what.split_once("; you have ").or_else(|| what.split_once(", you have "))?;
    let left = rest.split_whitespace().next()?.parse().ok()?;
    let name = name.strip_suffix(" in the Wilderness").unwrap_or(name);
    Some((name.to_string(), left, wild))
}

fn master_name(m: u16) -> &'static str { match m { KRYSTILIA => "Krystilia", TURAEL => "Turael", _ => "Vannaka" } }

/// Every frame, for every fighter: read the game's Slayer lines (messages by sequence number, so rcarmy's per-frame
/// drain of `w.messages` doesn't hide them, and the master's chat page while the dialogue runs).
pub fn observe(name: &str, w: &World) {
    FIGHTERS.lock().insert(name.to_string());
    if !enabled(name) { return; }
    let mut all = ST.lock();
    let st = all.entry(name.to_string()).or_default();
    // a new session (relog, reload) starts the World's counters again: read from the start, and ask the gem first
    if w.msg_seq < st.seq || w.chat_seq < st.chat_seen { st.seq = 0; st.chat_seen = 0; st.probed = false; st.keytest_sent = false; }
    for (seq, m) in w.recent.iter() {
        if *seq <= st.seq { continue; }
        st.seq = *seq;
        // the points total, from a completion's "giving you a total of T;" (the bot's own count for the 30-point skip)
        if let Some(p) = m.split("giving you a total of ").nth(1).and_then(|r| r.split(';').next()).and_then(|n| n.trim().parse().ok()) { st.points = Some(p); }
        if let Some(t) = parse_check(m) {
            if st.task.as_ref() != Some(&t) {
                say(name, format!("gem says {} {}{} left", t.left, t.name, if t.wild { " (Wilderness)" } else { "" }), false);
                if st.task.as_ref().is_none_or(|o| o.name != t.name || o.wild != t.wild) { st.since = Some(Instant::now()); st.deaths = 0; st.unsafe_route = false; st.kept_noted = false; }
            }
            st.task = Some(t);
        } else if m.contains("You need something new to hunt.") {
            st.task = None;
        } else if m.contains("Oh dear you are dead") {
            if let Some(t) = st.task.as_ref() {
                st.deaths += 1;
                say(name, format!("DIED on {} {} (death {} on this task)", t.left, t.name, st.deaths), true);
            }
        } else if m.contains("You've completed") && m.contains("return to a Slayer master") {
            st.probed = true;
            if let Some(t) = st.task.take() {
                let secs = st.since.map(|s| s.elapsed().as_secs()).unwrap_or(0);
                let who = if t.wild { "Krystilia, Wilderness" } else if turael_keeps(&t) && !VANNAKA_TASKS.contains(&t.name.as_str()) { "Turael" } else { "Vannaka" };
                say(name, format!("TASK COMPLETE {} ({who}) in {secs} s, {} deaths: {m}", t.name, st.deaths), true);
                st.done.push((t.name, t.wild, Instant::now()));
                st.deaths = 0; st.unsafe_route = false; st.kept_noted = false;
            }
        }
    }
    if w.chat.is_some() && w.chat_seq != st.chat_seen {
        let txt = w.chat_text();
        if let Some((n, t)) = parse_assignment(&txt) {
            st.chat_seen = w.chat_seq;
            let wild = st.asked == KRYSTILIA;
            say(name, format!("ASSIGNED {n} {t} by {}", master_name(st.asked)), true);
            if st.asked == TURAEL && st.task.is_some() { st.swaps += 1; say(name, format!("TURAEL swapped {:?} for {t} (swap {})", st.task.as_ref().map(|t| &t.name), st.swaps), true); }
            st.task = Some(Task { name: t, left: n, wild });
            st.check_due = true; st.shrunk = false;
            st.since = Some(Instant::now()); st.deaths = 0; st.unsafe_route = false; st.kept_noted = false;
        } else if st.skip_pending && txt.contains("Your task has been cancelled.") {
            st.skip_pending = false;
            st.chat_seen = w.chat_seq;
            st.points = txt.split("You have ").nth(1).and_then(|r| r.split_whitespace().next()).and_then(|n| n.parse().ok()).or(st.points);
            st.skips += 1;
            say(name, format!("SKIPPED {:?} for {SKIP_POINTS} points (skip {}, {:?} points left; streak kept)", st.task.as_ref().map(|t| &t.name), st.skips, st.points), true);
            st.task = None; st.probed = true;
        } else if let Some(p) = txt.split("cancel a task; you have ").nth(1).filter(|_| st.skip_pending).and_then(|r| r.split(|c: char| !c.is_ascii_digit()).next()).and_then(|n| n.parse().ok()) {
            st.chat_seen = w.chat_seq; st.points = Some(p);
            st.skip_pending = false;
            say(name, format!("skip refused: {p} points (under {SKIP_POINTS})"), false);
        } else if let Some(p) = txt.split("You have ").nth(1).filter(|r| r.contains(" Slayer points")).and_then(|r| r.split_whitespace().next()).and_then(|n| n.parse().ok()) {
            st.chat_seen = w.chat_seq; st.points = Some(p);
        } else if txt.contains("That's a task I'd give out myself") {
            st.chat_seen = w.chat_seq;
            st.refused = Some(Instant::now());
            say(name, format!("STUCK Turael won't change {:?}", st.task.as_ref().map(|t| &t.name)), true);
        } else if txt.contains("Although, it's not an assignment") || txt.contains("you will reset your") {
            st.chat_seen = w.chat_seq; // Turael's offer: the dialog answers "Yes, please."
        } else if let Some((nm, left, wild)) = parse_still(&txt) {
            st.chat_seen = w.chat_seq;
            say(name, format!("master says still {left} {nm} left"), false);
            let wild = wild.unwrap_or_else(|| st.task.as_ref().filter(|o| o.name == nm).map(|o| o.wild).unwrap_or(false));
            st.task = Some(Task { name: nm, left, wild }); st.probed = true;
        } else if txt.contains("too weak to take on my tasks") || txt.contains("not experienced enough for my tasks") {
            st.chat_seen = w.chat_seq;
            say(name, format!("refused: {}", txt.chars().take(140).collect::<String>()), false);
        }
    }
    // the 5-minute status line: task, kills left, tasks done, Turael swaps, Slayer xp/h
    let xp = w.stats.get(&18).map(|s| s.0).unwrap_or(0);
    let (x0, t0) = *st.xp0.get_or_insert((xp, Instant::now()));
    if st.status_at.is_none_or(|t| t.elapsed() > Duration::from_secs(300)) {
        st.status_at = Some(Instant::now());
        let h = t0.elapsed().as_secs_f64() / 3600.0;
        let rate = if h > 0.01 { (xp.saturating_sub(x0)) as f64 / h } else { 0.0 };
        eprintln!("[rcarmy] SLAYER {name}: task {:?}, done {}, swaps {}, deaths on task {}, Slayer xp {xp} ({rate:.0}/h)",
            st.task.as_ref().map(|t| (t.name.clone(), t.left, t.wild)), st.done.len(), st.swaps, st.deaths);
        // a task the bot can neither work nor hand to Turael: none by construction (tests::every_task_has_a_way_out)
        if let Some(t) = st.task.as_ref().filter(|t| !served(t) && turael_keeps(t) && !probing(name)) {
            say(name, format!("STUCK {} {}{} (no proven pen, and Turael won't change it)", t.left, t.name, if t.wild { " (Wilderness)" } else { "" }), true);
        }
    }
}

/// The master for the next task: Turael under combat 40 (Vannaka's gate); Krystilia (her list is all low-to-mid
/// Wilderness monsters with no combat gate) once the bot has Slayer 2 (she refuses Slayer 1), combat 60 and 50
/// hitpoints (ours); Vannaka otherwise. Turael gives 0 points, so a Steel strong enough for Vannaka sees him only to swap.
pub fn master_for(w: &World) -> u16 {
    let slayer = w.stats.get(&18).map(|s| s.1).unwrap_or(1);
    let hp = w.stats.get(&3).map(|s| crate::duel::base_level(s.0)).unwrap_or(10);
    if w.combat_level() < 40 { TURAEL } else if slayer >= 2 && w.combat_level() >= 60 && hp >= 50 { KRYSTILIA } else { VANNAKA }
}

/// How far a master is, in tiles (ours, standing in for the trip's ticks): Vannaka's post is underground, so from the
/// surface it is the Edgeville Dungeon trapdoor (3097,3468) plus the ~60 tiles under it
fn master_dist(w: &World, m: u16) -> i32 {
    let underground = w.pos().is_some_and(|(_, z, _)| z >= 6400);
    match m { KRYSTILIA => w.dist(KRYSTILIA_AT.0, KRYSTILIA_AT.1), TURAEL => w.dist(TURAEL_AT.0, TURAEL_AT.1),
        _ if underground => w.dist(VANNAKA_AT.0, VANNAKA_AT.1), _ => w.dist(3097, 3468) + 60 }
}

fn talk_to(m: u16) -> Vec<Action> {
    let at = match m { KRYSTILIA => KRYSTILIA_AT, TURAEL => TURAEL_AT, _ => VANNAKA_AT };
    vec![Action::Travel(Goal::near(0, at.0, at.1, if m == TURAEL { 1 } else { 2 })),
        Action::OpNpc { op: 1, ntype: m, until: Cond::ChatOpen, timeout: 20 },
        Action::Dialog { choices: vec!["another assignment", "I understand I must kill it", "Yes, please", "okay, great"], until: Cond::All(vec![]), timeout: 60 }]
}
/// the master's Rewards (Turael's transcript option, "Rewards.") and Cancel
fn skip_at(m: u16) -> Vec<Action> {
    let at = match m { KRYSTILIA => KRYSTILIA_AT, TURAEL => TURAEL_AT, _ => VANNAKA_AT };
    vec![Action::Travel(Goal::near(0, at.0, at.1, if m == TURAEL { 1 } else { 2 })),
        Action::OpNpc { op: 1, ntype: m, until: Cond::ChatOpen, timeout: 20 },
        Action::Dialog { choices: vec!["rewards for me", "Rewards.", "Cancel my task"], until: Cond::All(vec![]), timeout: 60 }]
}
fn gem_check() -> Vec<Action> { vec![Action::Wield { obj: GEM, until: Cond::Any(vec![Cond::Msg("more to go"), Cond::Msg("something new to hunt")]), timeout: 10 }] }

/// The Slayer part of the fighter plan (farm::fighter_plan asks first): buy a gem, get a task, check it with the gem,
/// hand a task it can't work to Turael. None: fight (farm's pen logic, with `pen` serving the task).
pub fn plan(name: &str, w: &World) -> Option<Vec<Action>> {
    if !enabled(name) || w.region() == crate::world::Region::TutorialIsland { return None; }
    let mut all = ST.lock();
    let st = all.entry(name.to_string()).or_default();
    // the gem: 1 coin from Krystilia, next to Edgeville bank (Vannaka's Trade is op4; Action::Shop sends op3)
    if !w.has(GEM) && w.inv.count(crate::ids::COINS) >= 1 {
        return Some(vec![Action::Travel(Goal::near(0, KRYSTILIA_AT.0, KRYSTILIA_AT.1, 2)),
            Action::Shop { npc: KRYSTILIA, sell: vec![], buy: Some((GEM, 0)), until: Cond::Has(GEM), timeout: 40 }]);
    }
    if KEYTEST.load(std::sync::atomic::Ordering::Relaxed) && !st.keytest_sent {
        st.keytest_sent = true;
        return Some(vec![Action::Cheat { cmd: "setvar slayer_key_test 1".into(), until: Cond::Msg("set slayer_key_test"), timeout: 10 }]);
    }
    let Some(t) = st.task.clone() else {
        // task unknown (a new session): the gem says, before any trip to a master
        if !st.probed && w.has(GEM) { st.probed = true; return Some(gem_check()); }
        // just logged in: the inventory isn't in yet (no gem seen), so a probe or a master trip would come before the
        // gem's Check (a relog re-pinned two probe tasks over live ones, 2026-11-27)
        if !st.probed && w.inv.slots.iter().all(|s| s.is_none()) { return Some(vec![Action::Wait { until: Cond::Has(GEM), timeout: 3 }]); }
        // TEST: pin the next probe task (proving its pen); the bot reads it back from the gem
        if test_mode() || probing(name) {
            let next = PROBE.lock().get(name).and_then(|ids| ids.get(st.probe_at).copied());
            if let Some(id) = next {
                st.probe_at += 1; st.shrunk = true; st.check_due = false;
                say(name, format!("PROBE task {id} ({} of the list)", st.probe_at), true);
                let mut v = vec![Action::Cheat { cmd: format!("setvar slayer_task {id}"), until: Cond::Msg("set slayer_task"), timeout: 10 },
                    Action::Cheat { cmd: "setvar slayer_count 3".into(), until: Cond::Msg("set slayer_count"), timeout: 10 }];
                v.extend(gem_check());
                return Some(v);
            }
        }
        let m = master_for(w);
        st.asked = m;
        return Some(talk_to(m));
    };
    // a task it can't work goes to Turael, unless he would keep it [T]
    let why = if !served(&t) && !probing(name) { Some("no proven pen") } else if st.deaths >= SWAP_DEATHS { Some("died twice on it") }
        else if st.unsafe_route { Some("no safe route") } else { None };
    if let Some(why) = why {
        // the 30-point skip at the task's own master keeps the streak [SR]: taken when that master is no farther than
        // Turael (tiles, Chebyshev: ours, standing in for ticks) or Turael won't take the task
        let own = if t.wild { KRYSTILIA } else if turael_keeps(&t) { TURAEL } else { VANNAKA };
        // (points unknown: the master's Rewards menu says, and refuses under 30, which the bot then knows)
        if st.points.is_none_or(|p| p >= SKIP_POINTS) && (turael_keeps(&t) || master_dist(w, own) <= master_dist(w, TURAEL)) {
            say(name, format!("to {} to SKIP {} {} for {SKIP_POINTS} points ({why})", master_name(own), t.left, t.name), true);
            st.asked = own; st.skip_pending = true;
            return Some(skip_at(own));
        }
        if !turael_keeps(&t) && st.refused.is_none_or(|r| r.elapsed() > Duration::from_secs(1800)) {
            say(name, format!("to TURAEL to swap {} {} ({why})", t.left, t.name), true);
            st.asked = TURAEL;
            return Some(talk_to(TURAEL));
        }
        if !st.kept_noted && why != "no proven pen" {
            st.kept_noted = true;
            say(name, format!("keeps {} {} ({why}; Turael won't change it, deaths are fine)", t.left, t.name), true);
        }
    }
    if test_mode() && !st.shrunk {
        st.shrunk = true;
        say(name, format!("TEST shrinks {} {} to 3", t.left, t.name), false);
        let mut v = vec![Action::Cheat { cmd: "setvar slayer_count 3".into(), until: Cond::Msg("set slayer_count"), timeout: 10 }];
        v.extend(gem_check());
        return Some(v);
    }
    // the gem's Check after an assignment and every 5 minutes on the task (the bot's own count of truth)
    if st.check_due || st.last_check.is_none_or(|c| c.elapsed() > Duration::from_secs(300)) {
        st.check_due = false; st.last_check = Some(Instant::now());
        return Some(gem_check());
    }
    None
}

/// 30-point skips so far
pub fn skips(name: &str) -> u32 { ST.lock().get(name).map(|s| s.skips).unwrap_or(0) }
/// Turael swaps so far
pub fn swaps(name: &str) -> u32 { ST.lock().get(name).map(|s| s.swaps).unwrap_or(0) }
/// completed tasks so far: (task, Krystilia's?)
pub fn done(name: &str) -> Vec<(String, bool)> { ST.lock().get(name).map(|s| s.done.iter().map(|(n, w, _)| (n.clone(), *w)).collect()).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_the_game_lines() {
        assert_eq!(parse_assignment("Vannaka Excellent, you're doing great. Your new task is to kill 52 hill giants."), Some((52, "hill giants".into())));
        assert_eq!(parse_check("You're assigned to kill hill giants; only 37 more to go."), Some(Task { name: "hill giants".into(), left: 37, wild: false }));
        assert_eq!(parse_check("You're assigned to kill skeletons in the Wilderness; only 3 more to go."), Some(Task { name: "skeletons".into(), left: 3, wild: true }));
        assert_eq!(parse_check("You need something new to hunt."), None);
        assert_eq!(parse_still("Vannaka You're still hunting ogres; you have 12 to go. Come back when you've finished your task."), Some(("ogres".into(), 12, None)));
        assert_eq!(parse_still("Krystilia You're still meant to be slaying rogues in the Wilderness; you have 3 to go. Come back"), Some(("rogues".into(), 3, Some(true))));
        assert_eq!(parse_still("Turael You're still hunting ghosts, you have 22 to go."), Some(("ghosts".into(), 22, None)));
        assert_eq!(parse_still("Turael You're still hunting hill giants. Although, it's not an assignment that I'd normally give..."), None);
    }
    /// Every task a Slayer Steel can hold has a way out: a proven pen, or Turael takes it (not on his list). And every
    /// Turael task has a proven pen (he won't change his own). So no bot holds a task it can neither work nor hand back.
    #[test]
    fn every_task_has_a_way_out() {
        let mut bad = vec![];
        for n in TURAEL_TASKS { let t = Task { name: n.to_string(), left: 1, wild: false }; if !served(&t) { bad.push(format!("Turael {n}")); } }
        for (list, wild) in [(VANNAKA_TASKS, false), (KRYSTILIA_TASKS, true)] {
            for n in list { let t = Task { name: n.to_string(), left: 1, wild }; if !served(&t) && turael_keeps(&t) { bad.push(format!("{} {n}", if wild { "Krystilia" } else { "Vannaka" })); } }
        }
        assert!(bad.is_empty(), "tasks with no proven pen that Turael won't change: {bad:?}");
    }
}
