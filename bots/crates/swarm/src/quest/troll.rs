//! Troll Stronghold (questlist:troll): Dunstan's law talisman (backlog item 6; law talismans have no drop in rev 274).
//! Content: server/content/scripts/quests/quest_troll/scripts/*.rs2, guide docs/guides/quests/troll.md. Needs Death
//! Plateau (quest/death.rs) and Agility 15 (every climbing rock); only death::PICKED take it.
//!
//! Progress `%troll_quest` (troll_journal.rs2): Denulth 10 → beat Dad in the arena 20 (he gives up below 20 hp:
//! troll_champion.rs2 defeat_dad; "I'll be going now.") → a troll general's prison key (drop_tables troll_commander.rs2,
//! to the top damage dealer) opens the prison door 30 → Twig's cell key (mountain_troll.rs2 drop) opens Godric's cell 40
//! → Dunstan: complete, and the law talisman (queue troll_quest_complete).
//!
//! Web walking has troll country since gen 14 (gen-webwalk.mts troll country: every hop below, gated by `learn`'s
//! varps), so any bot can walk out of it; a whole trip there carries too much troll danger for a Steel's risk cap, so the
//! spec still walks it hop by hop (`ROUTE`): Tenzing's hut and the stile (death.rs), the troll rocks 2856,3612 (climbing boots worn, bought from
//! Tenzing for 12 gp now that Death Plateau is done), two more rock climbs, the arena (Dad), its north exit, the troll
//! pass cave under the cliff, Trollheim's path, the stronghold door (level 2: the generals), its stairs down
//! to level 1, the prison door, the stairs down to the cells (level 0, Twig). Home: the stronghold's back exit
//! (2823,10048 → 2827,3646 by the secret door), the rocks 2833,3628, and the same rocks and stile back to Burthorpe.
//! Every area between two hops is an `Area` (quest::boxes); each hop is a stand tile, an op and a landing (Near 1:
//! forcemove landings can end a tile off).
//!
//! Prayer: every fight here (Dad, the generals' 38 max hit every 4 ticks, Twig) runs the flick controller (duel::flick_frame
//! on the quest's target: Protect from Melee at 43+ at zero drain, plus the boosts), which also turns them off after. The
//! spec never toggles a prayer itself.
use super::boxes::{Area, Rect};
use super::{db, journal_text, Do, Done, LocOp, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "troll", step };

pub const DAD: u16 = 1125;
pub const AT_DAD: (u8, i32, i32) = (0, 2911, 3612);
pub const GENERAL: u16 = 1115;
pub const AT_GENERAL: (u8, i32, i32) = (2, 2831, 10086);
pub const TWIG: u16 = 1128;
pub const AT_TWIG: (u8, i32, i32) = (0, 2832, 10079);
pub const PRISON_KEY: u16 = 3135;
pub const GODRIC_KEY: u16 = 3136;
pub const CELL_GODRIC: u16 = 3767;
pub const CELL_AT: (i32, i32) = (2832, 10078);
pub const LAW_TALISMAN: u16 = 1458;
const BOOTS: u16 = super::death::CLIMBING_BOOTS;
const COINS: u16 = crate::ids::COINS;

pub const KEEP: &[u16] = &[BOOTS, PRISON_KEY, GODRIC_KEY, LAW_TALISMAN, COINS];

// ---------- the areas along the way (fitted with quest::boxes fit from their seeds) ----------

pub const BOXES: &[&Area] = &[&ROCKS_N, &MID, &WEST, &ARENA, &ARENA_N, &PASS, &LOWER, &TOP, &MIDDLE, &CELL_STAIRS, &PRISON, &BACK, &HALL];
const ROCKS_N_R: &[Rect] = &[
    (0, 2856, 2857, 3613, 3614), (0, 2855, 2856, 3615, 3615), (0, 2854, 2855, 3616, 3616),
    (0, 2853, 2854, 3617, 3617), (0, 2852, 2853, 3618, 3618), (0, 2851, 2852, 3619, 3619),
    (0, 2847, 2852, 3620, 3620), (0, 2845, 2852, 3621, 3621), (0, 2844, 2853, 3622, 3622),
    (0, 2841, 2855, 3623, 3623), (0, 2836, 2856, 3624, 3624), (0, 2834, 2856, 3625, 3625),
    (0, 2833, 2858, 3626, 3627), (0, 2857, 2857, 3628, 3628)];
const MID_R: &[Rect] = &[
    (0, 2866, 2867, 3620, 3620), (0, 2864, 2870, 3621, 3621), (0, 2863, 2877, 3622, 3622),
    (0, 2862, 2877, 3623, 3623), (0, 2861, 2877, 3624, 3624), (0, 2861, 2863, 3625, 3625),
    (0, 2861, 2862, 3626, 3626), (0, 2861, 2861, 3627, 3627)];
const WEST_R: &[Rect] = &[
    (0, 2889, 2896, 3618, 3618), (0, 2886, 2896, 3619, 3619), (0, 2884, 2888, 3620, 3620),
    (0, 2880, 2886, 3621, 3621), (0, 2880, 2883, 3622, 3622), (0, 2880, 2880, 3623, 3623)];
const ARENA_R: &[Rect] = &[
    (0, 2909, 2910, 3598, 3598), (0, 2908, 2915, 3599, 3599), (0, 2905, 2916, 3600, 3600),
    (0, 2904, 2919, 3601, 3601), (0, 2903, 2920, 3602, 3602), (0, 2902, 2921, 3603, 3603),
    (0, 2900, 2922, 3604, 3604), (0, 2899, 2923, 3605, 3606), (0, 2899, 2924, 3607, 3607),
    (0, 2898, 2924, 3608, 3609), (0, 2899, 2924, 3610, 3610), (0, 2900, 2924, 3611, 3615),
    (0, 2899, 2924, 3616, 3616), (0, 2897, 2924, 3617, 3617), (0, 2897, 2923, 3618, 3619),
    (0, 2901, 2922, 3620, 3621), (0, 2902, 2921, 3622, 3622), (0, 2903, 2920, 3623, 3623),
    (0, 2904, 2920, 3624, 3624), (0, 2906, 2919, 3625, 3625), (0, 2908, 2919, 3626, 3626),
    (0, 2916, 2918, 3627, 3627), (0, 2916, 2917, 3628, 3628)];
const ARENA_N_R: &[Rect] = &[
    (0, 2916, 2917, 3629, 3630), (0, 2916, 2918, 3631, 3631), (0, 2900, 2918, 3632, 3634),
    (0, 2902, 2918, 3635, 3635), (0, 2903, 2918, 3636, 3636), (0, 2903, 2919, 3637, 3637),
    (0, 2904, 2917, 3638, 3638), (0, 2904, 2914, 3639, 3639), (0, 2904, 2912, 3640, 3640),
    (0, 2904, 2911, 3641, 3641), (0, 2903, 2910, 3642, 3642), (0, 2903, 2908, 3643, 3643)];
const PASS_R: &[Rect] = &[
    (0, 2906, 2908, 10019, 10019), (0, 2905, 2923, 10020, 10020), (0, 2905, 2925, 10021, 10021),
    (0, 2907, 2920, 10022, 10023), (0, 2908, 2920, 10024, 10024), (0, 2914, 2920, 10025, 10025),
    (0, 2914, 2922, 10026, 10026), (0, 2916, 2922, 10027, 10027), (0, 2920, 2926, 10028, 10028),
    (0, 2921, 2925, 10029, 10029), (0, 2914, 2925, 10030, 10030), (0, 2913, 2925, 10031, 10032),
    (0, 2904, 2925, 10033, 10033), (0, 2905, 2925, 10034, 10034), (0, 2906, 2924, 10035, 10035)];
const LOWER_R: &[Rect] = &[
    (0, 2880, 2909, 3654, 3654), (0, 2879, 2909, 3655, 3656), (0, 2878, 2910, 3657, 3657),
    (0, 2862, 2910, 3658, 3658), (0, 2861, 2910, 3659, 3659), (0, 2861, 2911, 3660, 3661),
    (0, 2859, 2912, 3662, 3662), (0, 2849, 2912, 3663, 3663), (0, 2847, 2912, 3664, 3664),
    (0, 2848, 2913, 3665, 3665), (0, 2850, 2913, 3666, 3666), (0, 2847, 2913, 3667, 3667),
    (0, 2846, 2913, 3668, 3668), (0, 2842, 2913, 3669, 3669), (0, 2841, 2914, 3670, 3671),
    (0, 2845, 2915, 3672, 3672), (0, 2842, 2915, 3673, 3673), (0, 2839, 2915, 3674, 3675),
    (0, 2839, 2916, 3676, 3678), (0, 2839, 2915, 3679, 3679), (0, 2839, 2916, 3680, 3683),
    (0, 2842, 2915, 3684, 3684), (0, 2848, 2915, 3685, 3685), (0, 2841, 2914, 3686, 3686),
    (0, 2844, 2914, 3687, 3687), (0, 2846, 2913, 3688, 3688), (0, 2841, 2913, 3689, 3689),
    (0, 2840, 2912, 3690, 3690), (0, 2841, 2912, 3691, 3691), (0, 2843, 2911, 3692, 3692),
    (0, 2844, 2910, 3693, 3693), (0, 2845, 2910, 3694, 3694), (0, 2846, 2910, 3695, 3695),
    (0, 2847, 2909, 3696, 3696), (0, 2872, 2908, 3697, 3697), (0, 2872, 2907, 3698, 3698),
    (0, 2872, 2906, 3699, 3699), (0, 2871, 2905, 3700, 3700), (0, 2871, 2903, 3701, 3701),
    (0, 2871, 2899, 3702, 3702), (0, 2871, 2897, 3703, 3703), (0, 2871, 2893, 3704, 3704),
    (0, 2861, 2892, 3705, 3705), (0, 2851, 2871, 3706, 3706), (0, 2843, 2868, 3707, 3707),
    (0, 2835, 2851, 3708, 3708), (0, 2834, 2844, 3709, 3709), (0, 2833, 2836, 3710, 3711)];
const TOP_R: &[Rect] = &[
    (2, 2839, 2855, 10049, 10049), (2, 2838, 2857, 10050, 10050), (2, 2837, 2858, 10051, 10051),
    (2, 2838, 2859, 10052, 10052), (2, 2833, 2860, 10053, 10053), (2, 2832, 2860, 10054, 10054),
    (2, 2832, 2861, 10055, 10055), (2, 2831, 2861, 10056, 10056), (2, 2831, 2862, 10057, 10057),
    (2, 2829, 2862, 10058, 10058), (2, 2828, 2862, 10059, 10060), (2, 2827, 2861, 10061, 10061),
    (2, 2827, 2860, 10062, 10062), (2, 2826, 2841, 10063, 10064), (2, 2826, 2840, 10065, 10065),
    (2, 2826, 2839, 10066, 10066), (2, 2825, 2839, 10067, 10067), (2, 2826, 2838, 10068, 10068),
    (2, 2822, 2837, 10069, 10069), (2, 2821, 2837, 10070, 10071), (2, 2822, 2837, 10072, 10072),
    (2, 2821, 2837, 10073, 10075), (2, 2822, 2837, 10076, 10076), (2, 2823, 2837, 10077, 10077),
    (2, 2824, 2837, 10078, 10079), (2, 2825, 2837, 10080, 10082), (2, 2824, 2837, 10083, 10083),
    (2, 2823, 2837, 10084, 10089), (2, 2824, 2837, 10090, 10091), (2, 2825, 2837, 10092, 10093),
    (2, 2826, 2837, 10094, 10094), (2, 2829, 2838, 10095, 10096), (2, 2829, 2839, 10097, 10099),
    (2, 2828, 2840, 10100, 10100), (2, 2828, 2841, 10101, 10101), (2, 2828, 2843, 10102, 10102),
    (2, 2830, 2844, 10103, 10103), (2, 2831, 2856, 10104, 10104), (2, 2832, 2857, 10105, 10106),
    (2, 2832, 2856, 10107, 10107), (2, 2833, 2856, 10108, 10108), (2, 2833, 2855, 10109, 10109),
    (2, 2841, 2854, 10110, 10110)];
const MIDDLE_R: &[Rect] = &[
    (1, 2839, 2840, 10049, 10049), (1, 2838, 2857, 10050, 10050), (1, 2837, 2858, 10051, 10051),
    (1, 2834, 2858, 10052, 10052), (1, 2833, 2860, 10053, 10054), (1, 2834, 2861, 10055, 10056),
    (1, 2835, 2862, 10057, 10057), (1, 2835, 2861, 10058, 10058), (1, 2836, 2860, 10059, 10059),
    (1, 2836, 2861, 10060, 10060), (1, 2837, 2861, 10061, 10061), (1, 2837, 2842, 10062, 10062),
    (1, 2837, 2837, 10063, 10063), (1, 2826, 2837, 10064, 10065), (1, 2826, 2838, 10066, 10066),
    (1, 2825, 2839, 10067, 10067), (1, 2826, 2838, 10068, 10068), (1, 2826, 2837, 10069, 10071),
    (1, 2825, 2837, 10072, 10074), (1, 2824, 2837, 10075, 10075), (1, 2823, 2837, 10076, 10077),
    (1, 2824, 2837, 10078, 10083), (1, 2823, 2837, 10084, 10085), (1, 2824, 2837, 10086, 10088),
    (1, 2825, 2837, 10089, 10089), (1, 2828, 2837, 10090, 10092), (1, 2827, 2837, 10093, 10094),
    (1, 2827, 2838, 10095, 10096), (1, 2827, 2839, 10097, 10099), (1, 2827, 2840, 10100, 10100),
    (1, 2827, 2841, 10101, 10101), (1, 2827, 2843, 10102, 10102), (1, 2827, 2844, 10103, 10103),
    (1, 2827, 2846, 10104, 10104), (1, 2839, 2846, 10105, 10106), (1, 2839, 2847, 10107, 10107),
    (1, 2839, 2841, 10108, 10109)];
const CELL_STAIRS_R: &[Rect] = &[
    (1, 2852, 2856, 10104, 10104), (1, 2851, 2857, 10105, 10105), (1, 2850, 2857, 10106, 10106),
    (1, 2848, 2856, 10107, 10107), (1, 2850, 2856, 10108, 10108), (1, 2850, 2855, 10109, 10109),
    (1, 2851, 2854, 10110, 10110)];
const PRISON_R: &[Rect] = &[
    (0, 2822, 2823, 10049, 10049), (0, 2823, 2825, 10050, 10050), (0, 2822, 2826, 10051, 10051),
    (0, 2822, 2827, 10052, 10052), (0, 2823, 2829, 10053, 10053), (0, 2825, 2831, 10054, 10055),
    (0, 2828, 2831, 10056, 10056), (0, 2827, 2835, 10057, 10057), (0, 2829, 2835, 10058, 10058),
    (0, 2829, 2837, 10059, 10059), (0, 2828, 2838, 10060, 10060), (0, 2829, 2838, 10061, 10061),
    (0, 2835, 2836, 10062, 10063), (0, 2829, 2836, 10064, 10064), (0, 2828, 2836, 10065, 10065),
    (0, 2827, 2836, 10066, 10066), (0, 2826, 2836, 10067, 10067), (0, 2825, 2838, 10068, 10068),
    (0, 2824, 2837, 10069, 10076), (0, 2832, 2837, 10077, 10084), (0, 2824, 2837, 10085, 10086),
    (0, 2825, 2837, 10087, 10087), (0, 2824, 2837, 10088, 10092), (0, 2825, 2837, 10093, 10093),
    (0, 2826, 2837, 10094, 10094), (0, 2827, 2838, 10095, 10096), (0, 2827, 2839, 10097, 10098),
    (0, 2826, 2839, 10099, 10099), (0, 2827, 2840, 10100, 10100), (0, 2827, 2841, 10101, 10101),
    (0, 2828, 2843, 10102, 10102), (0, 2830, 2844, 10103, 10103), (0, 2832, 2856, 10104, 10104),
    (0, 2832, 2857, 10105, 10105), (0, 2831, 2857, 10106, 10106), (0, 2830, 2856, 10107, 10107),
    (0, 2831, 2856, 10108, 10108), (0, 2832, 2855, 10109, 10109), (0, 2834, 2846, 10110, 10110)];
const BACK_R: &[Rect] = &[
    (0, 2833, 2834, 3629, 3629), (0, 2832, 2834, 3630, 3630), (0, 2831, 2834, 3631, 3631),
    (0, 2831, 2833, 3632, 3632), (0, 2830, 2832, 3633, 3633), (0, 2822, 2830, 3634, 3634),
    (0, 2822, 2828, 3635, 3635), (0, 2824, 2827, 3636, 3636), (0, 2824, 2825, 3637, 3637),
    (0, 2824, 2824, 3638, 3638), (0, 2823, 2824, 3639, 3640), (0, 2823, 2825, 3641, 3641),
    (0, 2824, 2826, 3642, 3642), (0, 2825, 2827, 3643, 3643), (0, 2825, 2828, 3644, 3644),
    (0, 2826, 2829, 3645, 3645), (0, 2827, 2828, 3646, 3646)];
pub const ROCKS_N: Area = Area::region("troll::past_rocks", ROCKS_N_R, &[(0, 2856, 3613), (0, 2858, 3626), (0, 2833, 3627)], "Death Plateau north of the troll rocks");
pub const MID: Area = Area::region("troll::on_ledge", MID_R, &[(0, 2861, 3626), (0, 2877, 3622)], "between the two rock climbs");
pub const WEST: Area = Area::region("troll::west_of_arena", WEST_R, &[(0, 2880, 3622), (0, 2896, 3618)], "the path up to the arena");
pub const ARENA: Area = Area::region("troll::in_arena", ARENA_R, &[(0, 2897, 3618), (0, 2916, 3628)], "Dad's arena");
pub const ARENA_N: Area = Area::region("troll::north_of_arena", ARENA_N_R, &[(0, 2916, 3629), (0, 2904, 3643)], "past the arena, below the cliff");
pub const PASS: Area = Area::region("troll::in_pass", PASS_R, &[(0, 2907, 10019), (0, 2906, 10035)], "the troll pass cave");
/// one walk from the pass's north exit to the stronghold door (the mountain shortcut rocks aren't needed)
pub const LOWER: Area = Area::region("troll::in_trollheim", LOWER_R, &[(0, 2908, 3654), (0, 2840, 3690)], "Trollheim from the pass to the stronghold");
pub const TOP: Area = Area::region("troll::stronghold_top", TOP_R, &[(2, 2837, 10090), (2, 2841, 10107)], "the stronghold's top floor (the generals)");
/// The generals' hall (troll_general 1115-1117 spawn 2831,10086 / 2822,10073 / 2829,10100: m44_157.jm2), west of TOP's
/// entrance strip behind a blocked strip at x 2833-2834; its one door is 3776 at 2838,10057 (fit from the spawns, doors closed).
/// From the strip the server's path to a general ends on 2835,10086: "I can't reach that!" (Ivo, Ned, Wyn Steel, 2026-11-28).
const HALL_R: &[Rect] = &[
    (2, 2833, 2834, 10053, 10053), (2, 2832, 2835, 10054, 10054), (2, 2832, 2836, 10055, 10055), (2, 2831, 2836, 10056, 10056),
    (2, 2831, 2838, 10057, 10057), (2, 2829, 2836, 10058, 10058), (2, 2828, 2836, 10059, 10060), (2, 2827, 2835, 10061, 10062),
    (2, 2826, 2834, 10063, 10064), (2, 2826, 2833, 10065, 10066), (2, 2825, 2833, 10067, 10067), (2, 2826, 2832, 10068, 10068),
    (2, 2822, 2832, 10069, 10069), (2, 2821, 2832, 10070, 10071), (2, 2822, 2832, 10072, 10072), (2, 2821, 2832, 10073, 10075),
    (2, 2822, 2832, 10076, 10076), (2, 2823, 2831, 10077, 10077), (2, 2824, 2828, 10078, 10079), (2, 2825, 2828, 10080, 10080),
    (2, 2825, 2827, 10081, 10081), (2, 2825, 2826, 10082, 10082), (2, 2824, 2830, 10083, 10083), (2, 2823, 2832, 10084, 10089),
    (2, 2824, 2827, 10090, 10090), (2, 2824, 2829, 10091, 10091), (2, 2825, 2831, 10092, 10092), (2, 2825, 2832, 10093, 10093),
    (2, 2826, 2832, 10094, 10094), (2, 2829, 2831, 10095, 10095), (2, 2829, 2830, 10096, 10098), (2, 2829, 2831, 10099, 10099),
    (2, 2828, 2832, 10100, 10100), (2, 2828, 2833, 10101, 10102), (2, 2830, 2834, 10103, 10103), (2, 2831, 2834, 10104, 10104),
    (2, 2832, 2835, 10105, 10106), (2, 2832, 2833, 10107, 10107), (2, 2833, 2833, 10108, 10109)];
pub const HALL: Area = Area::room("troll::in_generals_hall", HALL_R, &[(2, 2830, 10086), (2, 2822, 10073), (2, 2829, 10100)]);
/// a stand tile in the hall beside the general's spawn (web walking takes the door)
pub const IN_HALL: (u8, i32, i32) = (2, 2830, 10086);
pub fn in_generals_hall(w: &World) -> bool { HALL.at(w) }
pub const MIDDLE: Area = Area::region("troll::stronghold_mid", MIDDLE_R, &[(1, 2841, 10108), (1, 2847, 10107)], "the stronghold's middle floor");
pub const CELL_STAIRS: Area = Area::region("troll::by_prison_stairs", CELL_STAIRS_R, &[(1, 2848, 10107), (1, 2851, 10107)], "past the prison door");
pub const PRISON: Area = Area::region("troll::in_prison", PRISON_R, &[(0, 2852, 10105), (0, 2833, 10079), (0, 2823, 10050)], "the cells and the back exit");
pub const BACK: Area = Area::region("troll::by_back_door", BACK_R, &[(0, 2827, 3646), (0, 2833, 3629)], "outside the stronghold's back exit");

/// where along the way we stand (index into `ROUTE`'s areas), None: off the route (Burthorpe and the open map)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot { Hut, Yard, SecretWay, RocksN, Mid, West, Arena, ArenaN, Pass, TrollheimE, Corridor, Trollheim, Top, Middle, CellStairs, Prison, Back }

pub fn spot(w: &World) -> Option<Spot> {
    use super::death::{in_hut, in_yard, on_secret_way};
    let at = |a: &Area| a.at(w);
    // the secret way's box takes in the foot of the troll rocks (2856,3611): it comes before ROCKS_N
    Some(if in_hut(w) { Spot::Hut } else if in_yard(w) { Spot::Yard } else if on_secret_way(w) { Spot::SecretWay }
        else if at(&ROCKS_N) { Spot::RocksN } else if at(&MID) { Spot::Mid } else if at(&WEST) { Spot::West }
        else if at(&ARENA) { Spot::Arena } else if at(&ARENA_N) { Spot::ArenaN } else if at(&PASS) { Spot::Pass }
        else if at(&LOWER) { match w.pos() { Some((x, z, _)) if east_of_rocks(x, z) => Spot::TrollheimE, Some((x, z, _)) if in_corridor(x, z) => Spot::Corridor, _ => Spot::Trollheim } }
        else if at(&TOP) { Spot::Top }
        else if at(&MIDDLE) { Spot::Middle } else if at(&CELL_STAIRS) { Spot::CellStairs } else if at(&PRISON) { Spot::Prison }
        else if at(&BACK) { Spot::Back } else { return None })
}
pub fn in_pocket(w: &World) -> bool { spot(w).is_some() }

/// Trollheim's east strip, from the pass exit (2908,3654) north to the troll rocks (2910,3687) and the plateau's east end:
/// the tiles that reach the rocks' east stand without the climb (webwalk CLI, sturdy, no %troll_quest: walk ≤ distance +
/// 6, sampled every 2nd row). Everything else in LOWER is west of the rocks, toward the stronghold.
pub fn east_of_rocks(x: i32, z: i32) -> bool {
    let min_x = match z {
        ..=3657 => 2904, 3658..=3659 => 2905, 3660..=3661 => 2906, 3662..=3663 => 2908, 3664..=3665 => 2909,
        3666..=3669 => 2910, 3670..=3691 => 2911, 3692..=3695 => 2908, 3696..=3697 => 2906, 3698..=3699 => 2903, _ => 2897,
    };
    x >= min_x
}

/// West of the rocks, the south corridor (z 3684-3691 from 2876) and the plateau above it: the rocks are the way home
pub fn in_corridor(x: i32, z: i32) -> bool { x >= 2876 && z >= 3684 && !east_of_rocks(x, z) }

/// The thrower trolls (npcs 1130-1134, aggressive_ranged, huntrange and attackrange 8, line of sight, wanderrange 0:
/// quest_troll.npc) stand on the plateau at 2886-2902,3696-3700. Web walking weighs a tile in reach of five of them like
/// one in reach of one, so its plan home from the stronghold walked onto the plateau (2894,3697) even with the climb,
/// and without it (2891,3702) the whole way. Ivo Steel: "flee: 2 food left at hp 15 with 3 attacker(s), max 30" (3 × 10,
/// only the throwers hit 10 here) and DIED at 2901,3700 (2026-11-26). The spec walks the south corridor (2879,3689 ↔ the
/// rocks: thrower 1 alone reaches it) and climbs the rocks itself.
pub const THROWERS: &[(i32, i32)] = &[(2902, 3696), (2898, 3698), (2893, 3700), (2889, 3699), (2886, 3698)];
/// the corridor's west end: out of every thrower's reach (dz ≥ 9), west of the rocks
pub const CORRIDOR_W: (u8, i32, i32) = (0, 2879, 3689);

/// Where a Steel in Trollheim flees or rests (survive::refuge): its own side of the rocks, out of every thrower's 8 and
/// the melee trolls' 6 (death_troll_melee at 2843-2856,3673-3684; troll_melee1 at 2904,3642). A flee to Burthorpe from
/// west of the rocks was planned across the plateau.
pub fn refuge(w: &World) -> Option<(u8, i32, i32)> {
    match spot(w)? {
        Spot::TrollheimE => Some((0, 2912, 3670)),
        Spot::Corridor | Spot::Trollheim => Some((0, 2865, 3673)),
        _ => None,
    }
}

/// one loc op from a stand tile, done within `r` of the landing (Near ignores the level). A climb lands by forcemove and
/// may end a tile off (r 1); a door's landing is the tile beside its stand, so r 0, or the op would be done before it's
/// sent (failures.md class 4; `no_hop_is_done_on_its_stand` checks every hop)
macro_rules! hop {
    ($loc:expr, $x:expr, $z:expr, $at:expr, $land:expr) => { hop!($loc, $x, $z, $at, $land, 1) };
    ($loc:expr, $x:expr, $z:expr, $at:expr, $land:expr, $r:expr) => {
        Do::Locs { at: $at, r: 0, steps: &[LocOp { loc: $loc, x: $x, z: $z, op: 1, done: Done::Near($land.0, $land.1, $r) }] }
    };
}

// the hops, outward (quest_troll.rs2; landings from each script's movecoord / p_teleport)
/// troll_climbingrocks (rockslide_obstacle: to the far side of the rock); from the south only in climbing boots
pub const ROCKS_UP: Do = hop!(3748, 2856, 3612, (0, 2856, 3611), (2856, 3613));
pub const ROCKS_DOWN: Do = hop!(3748, 2856, 3612, (0, 2856, 3613), (2856, 3611));
/// troll_climbingrocks_top 2859,3626 from the west: exactmove +3
pub const LEDGE_UP: Do = hop!(3790, 2859, 3626, (0, 2858, 3626), (2861, 3626));
/// troll_climbingrocks_bottom 2860,3626 from the east: forcemove −2, −1
pub const LEDGE_DOWN: Do = hop!(3791, 2860, 3626, (0, 2861, 3626), (2858, 3626));
/// troll_climbingrocks_bottom 2878,3622 from the west: +2, +1
pub const LEDGE2_UP: Do = hop!(3791, 2878, 3622, (0, 2877, 3622), (2880, 3622));
/// troll_climbingrocks_top 2879,3622 from the east: −3
pub const LEDGE2_DOWN: Do = hop!(3790, 2879, 3622, (0, 2880, 3622), (2877, 3622));
/// troll_stronghold_arena_entrance_left (angle west: its tile is the arena side); the first time Dad shouts a chat
pub const ARENA_IN: Do = Do::OpLocChoose { loc: 3782, op: 1, x: 2897, z: 3618, at: (0, 2896, 3618), choices: &[], land: (2897, 3618) };
pub const ARENA_OUT_W: Do = hop!(3782, 2897, 3618, (0, 2897, 3618), (2896, 3618), 0);
/// troll_stronghold_arena_exit_left (angle south: its tile is the north side), open once Dad is beaten
pub const ARENA_OUT_N: Do = hop!(3785, 2916, 3629, (0, 2916, 3628), (2916, 3629), 0);
pub const ARENA_IN_N: Do = hop!(3785, 2916, 3629, (0, 2916, 3629), (2916, 3628), 0);
/// troll_pass_entrance 2903,3644 (angle west → 2907,10019); its exit 2906,10036 (west → 2908,3654)
pub const PASS_IN: Do = hop!(3757, 2903, 3644, (0, 2904, 3643), (2907, 10019));
pub const PASS_OUT_N: Do = hop!(3758, 2906, 10036, (0, 2906, 10035), (2908, 3654));
/// back: the entrance 2907,3652 (angle east → 2907,10035), the exit 2906,10017 (east → 2904,3643)
pub const PASS_IN_N: Do = hop!(3757, 2907, 3652, (0, 2908, 3654), (2907, 10035));
pub const PASS_OUT_S: Do = hop!(3758, 2906, 10017, (0, 2907, 10019), (2904, 3643));
/// troll_stronghold_door 2839,3689 → level 2 2837,10090; out by troll_stronghold_top_exit_mid → 2840,3690
/// the Trollheim rocks (troll_climbingrocks 3748 at 2910,3687: gen-webwalk troll:rocks@2910,3687), east stand → west, and back
pub const TROLLHEIM_ROCKS_W: Do = hop!(3748, 2910, 3687, (0, 2911, 3687), (2909, 3687));
pub const TROLLHEIM_ROCKS_E: Do = hop!(3748, 2910, 3687, (0, 2909, 3687), (2911, 3687));

pub const STRONGHOLD_IN: Do = hop!(3771, 2839, 3689, (0, 2840, 3690), (2837, 10090));
pub const STRONGHOLD_OUT: Do = hop!(3774, 2838, 10090, (2, 2837, 10090), (2840, 3690));
/// troll_stronghold_stairstop 2,2843,10108 (angle north: −2, −1 level) and up again by the stairs 1,2842,10108 (+3, +1).
/// Its `forceapproach=north` turns with the angle: a stairstop at angle north is operated from the EAST side only
/// (2845,10108 / 2845,10109: where the stairs up land, +3), not the west or south. Standing at 2841,10107 the server's
/// path to the loc ended with "I can't reach that!" (Ivo, Ned Steel, 2026-12-02: 6 timeouts, 'QUEST troll STUCK').
pub const DOWN_TO_1: Do = hop!(3789, 2843, 10108, (2, 2845, 10108), (2841, 10108), 0);
pub const UP_TO_2: Do = hop!(3788, 2842, 10108, (1, 2841, 10108), (2845, 10108));
/// the prison door 1,2848,10107 (angle west: its tile is the east side); the key on the first opening
pub const PRISON_DOOR_IN: Do = hop!(3780, 2848, 10107, (1, 2847, 10107), (2848, 10107), 0);
pub const PRISON_DOOR_OUT: Do = hop!(3780, 2848, 10107, (1, 2848, 10107), (2847, 10107), 0);
/// troll_stronghold_stairstop 1,2852,10107 (angle west: 0, −2, −1 level) and up by the stairs 0,2852,10106 (0, +3, +1)
/// (angle west: forceapproach north stays north: operated from the north side, 2852,10109 / 2853,10109 where the stairs up land)
pub const DOWN_TO_0: Do = hop!(3789, 2852, 10107, (1, 2852, 10109), (2852, 10105));
pub const UP_TO_1: Do = hop!(3788, 2852, 10106, (0, 2852, 10105), (2852, 10109));
/// troll_stronghold_exit 0,2823,10048 → 2827,3646 (the secret door's outside)
pub const BACK_EXIT: Do = hop!(3761, 2823, 10048, (0, 2823, 10050), (2827, 3646));
/// troll_climbingrocks 2833,3628 from the north: to 2833,3627
pub const BACK_ROCKS: Do = hop!(3748, 2833, 3628, (0, 2833, 3629), (2833, 3627));

/// The next hop outward (toward the prison) from where we stand.
pub fn outward(s: Spot, dad_beaten: bool) -> Option<Do> {
    use super::death::{HUT_TO_YARD, STILE_NORTH};
    Some(match s {
        Spot::Hut => HUT_TO_YARD,
        Spot::Yard => STILE_NORTH,
        Spot::SecretWay => ROCKS_UP,
        Spot::RocksN => LEDGE_UP,
        Spot::Mid => LEDGE2_UP,
        Spot::West => ARENA_IN,
        Spot::Arena if !dad_beaten => return None,
        Spot::Arena => ARENA_OUT_N,
        Spot::ArenaN => PASS_IN,
        Spot::Pass => PASS_OUT_N,
        // over the rocks, never across the throwers' plateau (THROWERS)
        Spot::TrollheimE => TROLLHEIM_ROCKS_W,
        Spot::Corridor | Spot::Trollheim => STRONGHOLD_IN,
        Spot::Top => DOWN_TO_1,
        Spot::Middle => PRISON_DOOR_IN,
        Spot::CellStairs => DOWN_TO_0,
        Spot::Prison | Spot::Back => return None,
    })
}

/// The next hop home (toward Burthorpe): the prison's back exit, else the way we came.
pub fn homeward(s: Spot) -> Option<Do> {
    use super::death::{OUT_OF_HUT, STILE_SOUTH, YARD_TO_HUT};
    Some(match s {
        Spot::Prison => BACK_EXIT,
        Spot::Back => BACK_ROCKS,
        Spot::CellStairs => PRISON_DOOR_OUT,
        Spot::Middle => UP_TO_2,
        Spot::Top => STRONGHOLD_OUT,
        Spot::TrollheimE => PASS_IN_N,
        // by the south corridor to the rocks (THROWERS): from the corridor or the plateau, the climb (its travel to the
        // stand is a straight walk along it); from further west, the corridor's west end first
        Spot::Corridor => TROLLHEIM_ROCKS_E,
        Spot::Trollheim => Do::Travel { at: CORRIDOR_W, r: 1 },
        Spot::Pass => PASS_OUT_S,
        Spot::ArenaN => ARENA_IN_N,
        Spot::Arena => ARENA_OUT_W,
        Spot::West => LEDGE2_DOWN,
        Spot::Mid => LEDGE_DOWN,
        Spot::RocksN => ROCKS_DOWN,
        Spot::SecretWay => STILE_SOUTH,
        Spot::Yard => YARD_TO_HUT,
        Spot::Hut => OUT_OF_HUT,
    })
}

/// A Steel left somewhere along the way on another quest: home.
pub fn leave(w: &World) -> Option<Do> { spot(w).and_then(homeward) }

// ---------- the journal ----------

/// `%troll_quest` from the journal: 0, 10, 20, 30, 40 (50 is the quest list's green)
pub fn progress(j: &str) -> u32 {
    if j.contains("i ve rescued godric") { 40 }
    else if j.contains("i have found my way into the prison") { 30 }
    else if j.contains("i have defeated the troll champion") { 20 }
    else if j.contains("i promised denulth that i would rescue godric") { 10 }
    else { 0 }
}

/// `%death_map`'s stage bits (0..3) and `%troll_quest`: perm varps the server never transmits, which gate troll country's
/// web-walking transports (gen-webwalk.mts TROLL: Tenzing's doors, the troll rocks, the arena exits, the prison door).
pub const VARP_DEATH_MAP: u16 = 315;
pub const VARP_TROLL_QUEST: u16 = 317;

/// Learn both from the journal and the quest list (swarm::known, kept across relogs; only ever raised). `%death_map` is
/// stored as its stage alone (the bet sits in bits 4..13), which is what the transports compare against.
pub fn learn(name: &str, w: &World) {
    let Some(d) = db() else { return };
    let done = |q: &str| d.quests.get(q).and_then(|q| super::qstate(w, q.com)) == Some(super::QState::Done);
    let j = journal_text(w, d);
    let map = if done("death") { 8 } else { super::death::map(&j) as i32 };
    let troll = if done("troll") { 50 } else { progress(&j) as i32 };
    for (v, x) in [(VARP_DEATH_MAP, map), (VARP_TROLL_QUEST, troll)] {
        if x > 0 && crate::known::get(name, v).unwrap_or(0) < x { crate::known::set(name, v, x); }
    }
}

// ---------- the steps ----------

fn step(stage: usize, w: &World) -> Do {
    use super::death::{in_hut, AT_DENULTH, AT_DUNSTAN, AT_TENZING, DENULTH, DUNSTAN, INTO_HUT, TENZING};
    let j = db().map(|d| journal_text(w, d)).unwrap_or_default();
    let t = if stage == 0 || j.contains("i can start this quest by speaking to denulth in his tent") { 0 } else { progress(&j) };
    let s = spot(w);
    match t {
        0 => match s {
            Some(s) => homeward(s).unwrap_or(Do::Wait { done: Done::Chat, timeout: 5 }),
            None => Do::Talk { npc: DENULTH, at: AT_DENULTH, choices: &["How goes your fight with the trolls?", "Is there anything I can do to help?", "I'll get Godric back!"] },
        },
        // home with Godric free: Dunstan
        40 => match s {
            Some(s) => homeward(s).unwrap_or(Do::Wait { done: Done::Chat, timeout: 5 }),
            None => Do::Talk { npc: DUNSTAN, at: AT_DUNSTAN, choices: &[] },
        },
        _ => {
            // climbing boots worn for the troll rocks (Tenzing sells them now: "Can I buy some Climbing boots?")
            let worn = w.worn.count(BOOTS) > 0;
            if !worn && matches!(s, None | Some(Spot::Hut | Spot::Yard | Spot::SecretWay)) {
                if w.has(BOOTS) { return Do::Wear { obj: BOOTS }; }
                // a banked pair before a new one (Ned Steel bought ~20: see below), one at a time (they don't stack)
                if w.bank_seen && w.bank.count(BOOTS) > 0 && s.is_none() { return Do::WithdrawN { obj: BOOTS, n: 1, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }; }
                if w.inv.count(COINS) < 12 { return Do::WithdrawN { obj: COINS, n: 100, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }; }
                // one pair: the talk ends on the first. Tenzing's menu loops back after a sale (death_sherpa.rs2 `while($op ! null)`),
                // and a plain Talk answered "Can I buy some Climbing boots?" again and again: Ned Steel bought ~20 (2026-11-26)
                if in_hut(w) { return Do::TalkFor { npc: TENZING, at: AT_TENZING, choices: &["Can I buy some Climbing boots?", "OK, sounds good."], gets: BOOTS, msg: "Tenzing has given you some Climbing boots" }; }
                return match s { Some(s) => homeward(s).unwrap(), None => INTO_HUT };
            }
            let Some(s) = s else { return INTO_HUT };
            match (t, s) {
                // Dad: fight until he gives up, then let him be
                (10, Spot::Arena) => Do::Fight { npc: DAD, at: AT_DAD, choices: &["I'll be going now."] },
                (10, s) => outward(s, false).unwrap_or(ARENA_IN),
                // a general's prison key, from inside their hall (the entrance strip only sees them across a blocked strip)
                (20, Spot::Top) if !w.has(PRISON_KEY) && !in_generals_hall(w) => Do::Travel { at: IN_HALL, r: 1 },
                (20, Spot::Top) if !w.has(PRISON_KEY) => Do::Kill { npc: GENERAL, at: AT_GENERAL, drop: PRISON_KEY },
                (20, Spot::Prison | Spot::Back) => homeward(s).unwrap(),
                (20, s) => outward(s, true).unwrap_or(BACK_EXIT),
                // Twig's key, then Godric's cell
                (30, Spot::Prison) if w.has(GODRIC_KEY) => Do::UseOnLocAt { obj: GODRIC_KEY, loc: CELL_GODRIC, x: CELL_AT.0, z: CELL_AT.1, at: (0, 2833, 10078), r: 1, done: Done::Lacks(GODRIC_KEY) },
                (30, Spot::Prison) => Do::Kill { npc: TWIG, at: AT_TWIG, drop: GODRIC_KEY },
                // out of the prison by its back exit (the secret door opens from outside only once used from inside)
                (30, Spot::Back) => homeward(s).unwrap(),
                (30, s) => outward(s, true).unwrap_or(BACK_EXIT),
                _ => Do::Wait { done: Done::Chat, timeout: 5 },
            }
        }
    }
}

/// How long one fight may take (exec's OpNpc timeout; quest::Do::Kill and Fight): Dad's 100 hp with his knockbacks, a
/// general's 140 under Protect from Melee, Twig's 71 levels. Everything else keeps the default.
pub fn fight_secs(npc: u16) -> Option<u64> {
    match npc { DAD => Some(300), GENERAL | 1116 | 1117 => Some(240), TWIG | 1126 => Some(150), _ => None }
}

/// What this Steel lacks for the quest (quest::missing): Death Plateau first, then Agility 15 (quest::train REQS "troll")
pub fn missing(w: &World) -> Option<String> {
    let done = db().and_then(|d| d.quests.get("death")).and_then(|q| super::qstate(w, q.com)) == Some(super::QState::Done);
    if !done { return Some("Death Plateau".into()); }
    super::train::missing("troll", w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, z: i32, l: u8) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.worn.slots = vec![None; 14];
        w.me.pos = Some((x, z, l));
        w
    }

    #[test]
    fn journal_progress() {
        let n = super::super::norm;
        assert_eq!(progress(&n("I promised Denulth that I would rescue Godric from the Troll Stronghold")), 10);
        assert_eq!(progress(&n("I promised Denulth ... I have defeated the Troll Champion. I have to find a way to get into the Troll Stronghold")), 20);
        assert_eq!(progress(&n("I have defeated the Troll Champion. I have found my way into the prison. I have to rescue Godric")), 30);
        assert_eq!(progress(&n("I've rescued Godric and Mad Eadgar. I should return and tell Dunstan his son is safe.")), 40);
    }

    #[test]
    fn every_spot_has_a_way_on_and_back() {
        let spots = [Spot::Hut, Spot::Yard, Spot::SecretWay, Spot::RocksN, Spot::Mid, Spot::West, Spot::Arena, Spot::ArenaN,
            Spot::Pass, Spot::TrollheimE, Spot::Corridor, Spot::Trollheim, Spot::Top, Spot::Middle, Spot::CellStairs, Spot::Prison, Spot::Back];
        for s in spots {
            assert!(homeward(s).is_some(), "{s:?} home");
            if !matches!(s, Spot::Prison | Spot::Back) { assert!(outward(s, true).is_some(), "{s:?} on"); }
        }
        assert_eq!(outward(Spot::Arena, false), None, "Dad first");
    }

    #[test]
    fn no_hop_is_done_on_its_stand() {
        for s in [Spot::Hut, Spot::Yard, Spot::SecretWay, Spot::RocksN, Spot::Mid, Spot::West, Spot::Arena, Spot::ArenaN, Spot::Pass,
            Spot::TrollheimE, Spot::Corridor, Spot::Trollheim, Spot::Top, Spot::Middle, Spot::CellStairs, Spot::Prison, Spot::Back] {
            for d in [outward(s, true), homeward(s)].into_iter().flatten() {
                let (at, done) = match &d {
                    Do::Locs { at, steps, .. } => (*at, steps[0].done.clone()),
                    Do::OpLocLand { at, land, .. } | Do::OpLocChoose { at, land, .. } => (*at, Done::Near(land.0, land.1, 0)),
                    Do::Travel { .. } => continue, // a walk: done on arrival
                    _ => unreachable!("{d:?}"),
                };
                let Done::Near(x, z, r) = done else { unreachable!() };
                assert!((at.1 - x).abs().max((at.2 - z).abs()) > r, "{s:?}: {d:?} is done on its stand tile");
            }
        }
    }

    #[test]
    fn hop_stand_tiles_are_in_their_spots() {
        // each hop's stand tile reads as the spot it leaves from (seeds of the boxes)
        let cases: &[(Do, Spot)] = &[(ROCKS_UP, Spot::SecretWay), (LEDGE_UP, Spot::RocksN), (LEDGE2_UP, Spot::Mid), (ARENA_IN, Spot::West),
            (ARENA_OUT_N, Spot::Arena), (PASS_IN, Spot::ArenaN), (PASS_OUT_N, Spot::Pass), (STRONGHOLD_IN, Spot::Trollheim),
            (TROLLHEIM_ROCKS_W, Spot::TrollheimE), (TROLLHEIM_ROCKS_E, Spot::Corridor),
            (DOWN_TO_1, Spot::Top), (PRISON_DOOR_IN, Spot::Middle), (DOWN_TO_0, Spot::CellStairs), (BACK_EXIT, Spot::Prison), (BACK_ROCKS, Spot::Back),
            (ROCKS_DOWN, Spot::RocksN), (LEDGE_DOWN, Spot::Mid), (LEDGE2_DOWN, Spot::West), (ARENA_OUT_W, Spot::Arena), (ARENA_IN_N, Spot::ArenaN),
            (PASS_IN_N, Spot::TrollheimE), (PASS_OUT_S, Spot::Pass), (STRONGHOLD_OUT, Spot::Top), (UP_TO_2, Spot::Middle),
            (PRISON_DOOR_OUT, Spot::CellStairs)];
        for (d, s) in cases {
            let a = match d { Do::Locs { at, .. } | Do::OpLocChoose { at, .. } => *at, _ => unreachable!() };
            assert_eq!(spot(&at(a.1, a.2, a.0)), Some(*s), "{d:?}");
        }
    }

    /// Trollheim: over the rocks both ways, never across the throwers' plateau (Ivo Steel DIED at 2901,3700, 2026-11-26)
    #[test]
    fn trollheim_keeps_off_the_throwers() {
        let sp = |x, z| spot(&at(x, z, 0));
        // the pass exit and the east strip: on over the rocks, home by the pass
        for (x, z) in [(2908, 3654), (2912, 3670), (2911, 3687), (2909, 3694)] {
            assert_eq!(sp(x, z), Some(Spot::TrollheimE), "{x},{z}");
        }
        assert_eq!(outward(Spot::TrollheimE, true), Some(TROLLHEIM_ROCKS_W));
        assert_eq!(homeward(Spot::TrollheimE), Some(PASS_IN_N));
        // the rocks' west foot, the corridor and the plateau west of the strip: home by the climb
        for (x, z) in [(2909, 3687), (2879, 3689), (2890, 3700)] {
            assert_eq!(sp(x, z), Some(Spot::Corridor), "{x},{z}");
        }
        assert_eq!(homeward(Spot::Corridor), Some(TROLLHEIM_ROCKS_E));
        // further west (the stronghold's door, the melee trolls' slope): the corridor's west end first
        for (x, z) in [(2840, 3690), (2857, 3667), (2865, 3673)] {
            assert_eq!(sp(x, z), Some(Spot::Trollheim), "{x},{z}");
        }
        assert_eq!(homeward(Spot::Trollheim), Some(Do::Travel { at: CORRIDOR_W, r: 1 }));
        assert_eq!(spot(&at(CORRIDOR_W.1, CORRIDOR_W.2, 0)), Some(Spot::Corridor), "the walk ends where the climb starts");
        // every waypoint and refuge is out of every thrower's 8
        let far = |(x, z): (i32, i32)| THROWERS.iter().all(|&(tx, tz)| (tx - x).abs().max((tz - z).abs()) > 8);
        for p in [(2911, 3687), (2909, 3687), (CORRIDOR_W.1, CORRIDOR_W.2), (2912, 3670), (2865, 3673)] { assert!(far(p), "{p:?}"); }
        // a flee from the plateau stays on its own side of the rocks (not a walk across it to Burthorpe)
        assert_eq!(refuge(&at(2901, 3700, 0)), Some((0, 2912, 3670)), "Ivo's tile: the east strip");
        assert_eq!(refuge(&at(2888, 3702, 0)), Some((0, 2865, 3673)));
        assert_eq!(super::super::survive::refuge(&at(2850, 3680, 0), Some((0, 2898, 3567))), (0, 2865, 3673));
        assert_eq!(refuge(&at(2896, 3530, 0)), None, "Burthorpe: the stage's own safe spot");
    }

    /// the stairs-down hops stand where the engine lets the loc be operated (the generated transports' approach tiles,
    /// which come from reachedLoc with forceapproach): the first version stood west of the stairstop and never got down
    #[test]
    fn the_stairstop_hops_stand_on_the_approach_side() {
        let Ok(t) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/webwalk/transports.json")) else { return };
        let v: serde_json::Value = serde_json::from_str(&t).unwrap();
        for (hop, loc, x, z) in [(DOWN_TO_1, 3789u16, 2843, 10108), (DOWN_TO_0, 3789, 2852, 10107)] {
            let Do::Locs { at, .. } = hop else { panic!() };
            let ok = v["transports"].as_array().unwrap().iter().any(|tr| {
                tr["loc"][0] == loc && tr["loc"][1] == x && tr["loc"][2] == z && tr["level"] == at.0
                    && tr["edges"].as_array().unwrap().iter().any(|e| e[0] == at.1 && e[1] == at.2)
            });
            assert!(ok, "{loc} at {x},{z}: stand {at:?} is not an approach tile of the loc");
        }
    }

    #[test]
    fn steps_along_the_way() {
        let mut w = at(2896, 3530, 0);
        assert!(matches!(step(0, &w), Do::Talk { npc: super::super::death::DENULTH, .. }));
        // started, no boots: Tenzing's hut first
        let j = |w: &mut World, t: &str| { if let Some(d) = db() { w.texts.insert(d.journal_coms[0], t.into()); } };
        j(&mut w, "I promised Denulth that I would rescue Godric from the Troll Stronghold");
        w.inv.slots[0] = Some((COINS, 500));
        if db().is_some() {
            assert_eq!(step(1, &w), super::super::death::INTO_HUT);
            // a banked pair first (one: they don't stack), and in the hut one bought pair ends the talk (Ned Steel bought ~20)
            let mut b = at(2896, 3530, 0); b.texts = w.texts.clone(); b.inv.slots[0] = Some((COINS, 500));
            b.bank_seen = true; b.bank.slots = vec![Some((BOOTS, 19))];
            assert_eq!(step(1, &b), Do::WithdrawN { obj: BOOTS, n: 1, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR });
            let mut hut = at(2821, 3555, 0); hut.texts = w.texts.clone(); hut.inv.slots[0] = Some((COINS, 500));
            assert!(matches!(step(1, &hut), Do::TalkFor { npc: crate::quest::death::TENZING, gets: BOOTS, .. }), "{:?}", step(1, &hut));
            w.worn.slots[10] = Some((BOOTS, 1));
            let w2 = { let mut x = at(2905, 3615, 0); x.texts = w.texts.clone(); x.worn = w.worn.clone(); x };
            assert!(matches!(step(1, &w2), Do::Fight { npc: DAD, .. }));
            let mut top = at(2837, 10090, 2); top.worn = w.worn.clone();
            j(&mut top, "I have defeated the Troll Champion.");
            // the prayers are the flick controller's (duel::flick_frame): the spec never toggles one, on or off
            top.stats.insert(crate::duel::PRAYER, (60000, 44));
            // the entrance strip (and the strip tile the server's path ended on, 2835,10086) walks into the generals' hall first
            assert_eq!(step(3, &top), Do::Travel { at: IN_HALL, r: 1 });
            let mut strip = at(2835, 10086, 2); strip.worn = w.worn.clone(); strip.texts = top.texts.clone();
            assert_eq!(step(3, &strip), Do::Travel { at: IN_HALL, r: 1 }, "across the blocked strip from the general");
            let mut hall = at(IN_HALL.1, IN_HALL.2, 2); hall.worn = w.worn.clone(); hall.texts = top.texts.clone();
            hall.stats = top.stats.clone();
            assert_eq!(spot(&hall), Some(Spot::Top), "the hall is part of TOP");
            for on in [0, 1] {
                hall.varps.insert(crate::duel::VARP_PROTECT_MELEE, on);
                assert!(matches!(step(3, &hall), Do::Kill { npc: GENERAL, drop: PRISON_KEY, .. }), "Protect {on}");
            }
            for (x, z) in [(2822, 10073), (2829, 10100)] { assert!(HALL.has(x, z, 2), "general spawn {x},{z} in the hall"); }
            for (x, z) in [(2835, 10086), (2837, 10090), (2841, 10107)] { assert!(!HALL.has(x, z, 2), "{x},{z} is the entrance strip"); }
            top.inv.slots[1] = Some((PRISON_KEY, 1));
            assert_eq!(step(3, &top), DOWN_TO_1, "key in hand, Protect still on: on down");
            let mut pr = at(2835, 10080, 0); pr.worn = w.worn.clone();
            j(&mut pr, "I have found my way into the prison.");
            assert!(matches!(step(6, &pr), Do::Kill { npc: TWIG, .. }));
            pr.inv.slots[1] = Some((GODRIC_KEY, 1));
            assert!(matches!(step(6, &pr), Do::UseOnLocAt { obj: GODRIC_KEY, loc: CELL_GODRIC, .. }));
            j(&mut pr, "I've rescued Godric. I should return and tell Dunstan his son is safe.");
            assert_eq!(step(7, &pr), BACK_EXIT);
        }
    }
}
