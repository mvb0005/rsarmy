//! Castle Wars (docs/factions/features/castle-wars.md, content `scripts/minigames/game_castlewars/`). Every house's
//! bot can be sent on it: bank what isn't allowed in, travel to the lobby (Ring of Duelling), enter through the Guthix
//! (autofill) portal, and play for its own points. The bot reads only what a client is sent: the rev 377 overlay's
//! varps (the scores, flags and minutes its CS1 draws), the hint arrow, its own inventory and worn items, the other players' worn items (their team
//! cloak, a carried standard) from their APPEARANCE blocks, the npcs and locs in view, and chat messages.
//!
//! The rules live in the content; this file is the player. `Brain::tick` is called every frame (the test harness
//! `bin/castlewarstest.rs --game` and rcarmy's `Job::CastleWars` both drive it).
use crate::net::Out;
use crate::world::World;

// ---- ids (server/content pack files; the castle-wars content branch)
/// the overlay's transmitted varps (rev 377's 378, 377 and 380): one side's state each, and the minutes
pub const VARP_HUD_SARA: u16 = 503;
pub const VARP_HUD_ZAM: u16 = 504;
pub const VARP_HUD_MINS: u16 = 505;
/// the bits of a side's varp, as rev 377 laid them out (content configs/castlewars.varbit)
pub mod hud {
    pub fn door(v: i32) -> u32 { (v & 0x7f) as u32 }
    pub fn side_unlocked(v: i32) -> bool { v >> 7 & 1 == 1 }
    pub fn rocks_cleared(v: i32, i: u8) -> bool { v >> (8 + i) & 1 == 1 }
    pub fn catapult_destroyed(v: i32) -> bool { v >> 10 & 1 == 1 }
    pub fn flag(v: i32) -> u32 { (v >> 21 & 3) as u32 }
    pub fn score(v: i32) -> u32 { (v >> 24 & 0xff) as u32 }
}
pub const COM_WORN: u16 = 1688; // wornitems:wear
pub const IF_SCOREBOARD: u16 = 11450; // castlewars_scoreboard (rev 377 interface 11333)
pub const COM_SCOREBOARD_SARA: u16 = 11452; // "Saradomin: N" wins
pub const COM_SCOREBOARD_ZAM: u16 = 11453;
pub const COM_SHOP_TITLE: u16 = 3901; // shop_template:com_76 (the exchange opens in the shop frame)
pub const LOC_SCOREBOARD: u16 = 4484; // castlewars_scoreboard

pub const LOC_SARA_PORTAL: u16 = 4387;
pub const LOC_ZAM_PORTAL: u16 = 4388;
pub const LOC_GUTHIX_PORTAL: u16 = 4408;
pub const LOC_SARA_QUIT: u16 = 4406;
pub const LOC_ZAM_QUIT: u16 = 4407;
pub const LOC_SARA_STAND: u16 = 4377; // the empty stand ("Return")
pub const LOC_ZAM_STAND: u16 = 4378;
pub const LOC_SARA_STANDARD: u16 = 4882; // loc377_4902: the stand holding its standard ("Capture")
pub const LOC_ZAM_STANDARD: u16 = 4883;
pub const LOC_SARA_DROPPED: u16 = 4880; // loc377_4900: a dropped standard ("Take")
pub const LOC_ZAM_DROPPED: u16 = 4881;
pub const LOC_SARA_WAIT_EXIT: u16 = 4389;
pub const LOC_ZAM_WAIT_EXIT: u16 = 4390;
pub const LOC_ROCKS: u16 = 4437;
pub const LOC_ROCKS_CRACKED: u16 = 4438;
pub const LOC_CAVEWALL: u16 = 4448;
pub const LOC_SARA_SPAWN_LADDER: u16 = 4897; // loc377_6280
pub const LOC_ZAM_SPAWN_LADDER: u16 = 4898;
pub const LOC_SARA_SPAWNDOOR: u16 = 4891; // loc377_4469 Energy Barrier
pub const LOC_ZAM_SPAWNDOOR: u16 = 4892;
pub const LOC_SARA_MAINDOOR_L: u16 = 4424;
pub const LOC_SARA_MAINDOOR_R: u16 = 4423;
pub const LOC_ZAM_MAINDOOR_L: u16 = 4428;
pub const LOC_ZAM_MAINDOOR_R: u16 = 4427;
pub const LOC_SARA_BROKEN_L: u16 = 4431;
pub const LOC_ZAM_BROKEN_L: u16 = 4433;
pub const LOC_SARA_SIDEDOOR: u16 = 4465;
pub const LOC_SARA_SIDEDOOR_OPEN: u16 = 4466;
pub const LOC_ZAM_SIDEDOOR: u16 = 4890; // loc377_4467
pub const LOC_ZAM_SIDEDOOR_OPEN: u16 = 4468;
pub const LOC_SARA_CATAPULT: u16 = 4382;
pub const LOC_ZAM_CATAPULT: u16 = 4381;
pub const LOC_SARA_CATAPULT_BROKEN: u16 = 4386;
pub const LOC_TABLE_BANDAGES: u16 = 4458;
pub const LOC_TABLE_TOOLBOX: u16 = 4459;
pub const LOC_TABLE_ROCKS: u16 = 4460;
pub const LOC_TABLE_BARRICADES: u16 = 4461;
pub const LOC_TABLE_POTION: u16 = 4463;
pub const LOC_TAP: u16 = 4482;
pub const LOC_BANKCHEST: u16 = 4483;
pub const LOC_STAIRS_UP: u16 = 4417; // castlewars_outsidestairs_saradomin (and 4418 zamorak)
pub const LOC_TOPSTAIR: u16 = 4415;

pub const OBJ_SARA_STANDARD: u16 = 3922; // obj377_4037 Saradomin banner
pub const OBJ_ZAM_STANDARD: u16 = 3923;
pub const OBJ_SARA_CLOAK: u16 = 3924; // obj377_4041 hooded cloak
pub const OBJ_ZAM_CLOAK: u16 = 3925;
pub const OBJ_BANDAGES: u16 = 3929;
pub const OBJ_TOOLKIT: u16 = 3930;
pub const OBJ_BARRICADE: u16 = 3931;
pub const OBJ_EXPLOSIVE: u16 = 3927;
pub const OBJ_TICKET: u16 = 3933;
pub const OBJ_RED_HELM: u16 = 3937; // obj377_4071
pub const OBJ_TINDERBOX: u16 = 590;
pub const OBJ_ROCK: u16 = 3926; // obj377_4043 catapult rock
pub const OBJ_BUCKET: u16 = 1925;
pub const OBJ_BUCKET_WATER: u16 = 1929;
pub const OBJ_COINS: u16 = 995;

pub const NPC_LANTHUS: u16 = 1360;
/// a god's portal turns a player wearing another god's items into one of these until the game starts ([OSW])
pub const NPC_SHEEP: u16 = 1365; // npc377_1529
pub const NPC_RABBIT: u16 = 1366; // npc377_1530
pub const NPC_IMP: u16 = 1367; // npc377_1531
pub const OBJ_UNHOLY_SYMBOL: u16 = 1724; // blessedsnake (Zamorak)
pub const NPC_BARRICADE_SARA: u16 = 1361;
pub const NPC_BARRICADE_ZAM: u16 = 1363;
pub const NPC_BARRICADE_SARA_BURNING: u16 = 1362;
pub const NPC_BARRICADE_ZAM_BURNING: u16 = 1364;

pub const SARA: u8 = 1;
pub const ZAM: u8 = 2;

// ---- places (Saradomin's; Zamorak's are the mirror: x' = 4799 - x, z' = 6207 - z)
pub fn mirror((x, z): (i32, i32)) -> (i32, i32) { (4799 - x, 6207 - z) }
pub fn tc(team: u8, sara: (i32, i32)) -> (i32, i32) { if team == ZAM { mirror(sara) } else { sara } }
pub fn other(team: u8) -> u8 { if team == SARA { ZAM } else { SARA } }
/// the lobby (Ring of Duelling landing, the portals' row, Lanthus, the bank chest)
pub const LOBBY: (i32, i32) = (2442, 3086);
pub const GUTHIX_PORTAL: (i32, i32) = (2436, 3089);
pub const SARA_PORTAL: (i32, i32) = (2436, 3096);
pub const ZAM_PORTAL: (i32, i32) = (2436, 3082);
pub const BANKCHEST: (i32, i32) = (2444, 3083);
/// Saradomin's standard on the tower roof (level 3)
pub const SARA_STAND: (i32, i32) = (2429, 3074);
/// the spawn room (level 1): 2423..2431 × 3072..3080; its west barrier and the trapdoor ladder up
pub const SARA_SPAWN_BARRIER: (i32, i32) = (2422, 3076);
pub const SARA_SPAWN_LADDER: (i32, i32) = (2429, 3074);
/// the large door (level 0) and its outer side; the side door (level 0, west wall)
pub const SARA_MAINDOOR: (i32, i32) = (2427, 3088);
pub const SARA_MAINDOOR_OUT: (i32, i32) = (2427, 3089);
pub const SARA_SIDEDOOR: (i32, i32) = (2415, 3073);
/// the stairs, ground → roof: (level, x, z, loc) to op on the way up
pub const SARA_STAIRS_UP: [(u8, i32, i32, u16); 3] = [(0, 2419, 3078, 4417), (1, 2428, 3081, 4417), (2, 2425, 3074, 4417)];
pub const ZAM_STAIRS_UP: [(u8, i32, i32, u16); 3] = [(0, 2380, 3127, 4418), (1, 2369, 3126, 4418), (2, 2374, 3131, 4418)];
/// the middle of the battlefield
pub const FIELD: (i32, i32) = (2400, 3103);

pub fn in_arena(x: i32, z: i32) -> bool { (2368..=2434).contains(&x) && (3072..=3135).contains(&z) }
/// the lobby, a waiting room, the arena or its tunnels
pub fn at_castle_wars(x: i32, z: i32) -> bool { in_lobby(x, z) || in_waiting(x, z) != 0 || in_arena(x, z) || in_tunnels(x, z) }
/// the tunnels under the arena (square 37,148, not the waiting rooms)
pub fn in_tunnels(x: i32, z: i32) -> bool { (2368..=2431).contains(&x) && (9472..=9535).contains(&z) && in_waiting(x, z) == 0 }
pub fn in_lobby(x: i32, z: i32) -> bool { (2435..=2452).contains(&x) && (3076..=3106).contains(&z) }
/// the waiting rooms under the arena (rev 377): Saradomin's south-west, Zamorak's north-east
pub fn in_waiting(x: i32, z: i32) -> u8 {
    if (2370..=2390).contains(&x) && (9481..=9497).contains(&z) { SARA } else if (2410..=2431).contains(&x) && (9513..=9534).contains(&z) { ZAM } else { 0 }
}
pub const SARA_WAIT_EXIT: (i32, i32) = (2374, 9486);
pub const ZAM_WAIT_EXIT: (i32, i32) = (2424, 9529);
pub fn in_spawn_room(team: u8, x: i32, z: i32, level: u8) -> bool {
    let (x, z) = tc(team, (x, z)); // the mirror is its own inverse
    level == 1 && (2423..=2431).contains(&x) && (3072..=3080).contains(&z)
}
/// a team's castle, any floor (content ~cw_in_castle)
pub fn in_castle(team: u8, x: i32, z: i32, level: u8) -> bool {
    let (x, z) = tc(team, (x, z));
    if level == 0 { (2414..=2431).contains(&x) && (3072..=3087).contains(&z) } else { (2411..=2433).contains(&x) && (3072..=3091).contains(&z) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize)]
pub enum Flag { #[default] Safe, Taken, Dropped }

/// the game as the player sees it: the overlay (its varps), our worn team cloak and where we stand
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct View {
    /// our team in a game (the team cloak we wear, inside the arena or its tunnels), 0 = not in a game
    pub team: u8,
    /// the waiting room we stand in (1 Saradomin, 2 Zamorak), 0 = none
    pub waiting: u8,
    pub score: [u32; 2],
    pub flag: [Flag; 2],
    /// game minutes left in a game; minutes to the next game in a waiting room
    pub minutes: u32,
    /// the large doors' health %
    pub door: [u32; 2],
}

impl View {
    pub fn read(w: &World) -> View {
        let mut v = View::default();
        let Some((x, z, _)) = w.pos() else { return v };
        let var = |id: u16| w.varps.get(&id).copied().unwrap_or(0);
        let (s, zm) = (var(VARP_HUD_SARA), var(VARP_HUD_ZAM));
        let flag = |f: u32| match f { 1 => Flag::Taken, 2 => Flag::Dropped, _ => Flag::Safe };
        v.score = [hud::score(s), hud::score(zm)];
        v.flag = [flag(hud::flag(s)), flag(hud::flag(zm))];
        v.door = [hud::door(s), hud::door(zm)];
        v.minutes = var(VARP_HUD_MINS).max(0) as u32;
        v.waiting = in_waiting(x, z);
        if in_arena(x, z) || in_tunnels(x, z) {
            v.team = match my_worn(w, 1) { OBJ_SARA_CLOAK => SARA, OBJ_ZAM_CLOAK => ZAM, _ => 0 };
        }
        v
    }
    pub fn flag_of(&self, team: u8) -> Flag { self.flag[(team.max(1) - 1) as usize] }
    pub fn score_of(&self, team: u8) -> u32 { self.score[(team.max(1) - 1) as usize] }
}

/// the team another player is on, from the cloak it wears (its APPEARANCE block)
pub fn team_of(w: &World, pid: u16) -> u8 {
    match w.others.worn.get(&pid).map(|s| s[1]) { Some(OBJ_SARA_CLOAK) => SARA, Some(OBJ_ZAM_CLOAK) => ZAM, _ => 0 }
}
/// the standard another player carries (its APPEARANCE block's weapon slot)
pub fn standard_of(w: &World, pid: u16) -> u8 {
    match w.others.worn.get(&pid).map(|s| s[3]) { Some(OBJ_SARA_STANDARD) => SARA, Some(OBJ_ZAM_STANDARD) => ZAM, _ => 0 }
}
/// what we wear in a slot: our worn inventory, else our own APPEARANCE block (pid 0 in Others: the local player's
/// block, which the server sends on every change, even when the worn inventory isn't transmitted to us)
pub fn my_worn(w: &World, slot: usize) -> u16 {
    if let Some(Some((o, _))) = w.worn.slots.get(slot) { return *o; }
    w.others.worn.get(&0).map(|s| s[slot]).unwrap_or(0)
}
/// the standard we carry
pub fn my_standard(w: &World) -> u8 {
    match my_worn(w, 3) { OBJ_SARA_STANDARD => SARA, OBJ_ZAM_STANDARD => ZAM, _ => 0 }
}
/// the pids in view on a team
pub fn players_on(w: &World, team: u8) -> Vec<u16> {
    w.others.order.iter().copied().filter(|p| team_of(w, *p) == team).collect()
}

/// what may go in ([OSW]; the content's ~cw_allowed_item): potions, runes, worn and wielded gear (no capes, so tools
/// that wield go in: an axe, a pickaxe), a tinderbox, tickets. Everything else (coins, food, logs, ore) waits in the
/// lobby's bank chest; a sworn Unbanked never opens a bank, so it can't go while it carries any (`trip_tick`).
pub fn allowed_in(obj: u16) -> bool {
    (554..=566).contains(&obj) || POTIONS.iter().any(|r| r.contains(&obj) && (obj - r.start()) % 2 == 0) || obj == OBJ_TINDERBOX || obj == OBJ_TICKET
        || obj == OBJ_SARA_CLOAK || obj == OBJ_ZAM_CLOAK || RINGS.contains(&obj)
        || crate::gear::get(obj).is_some_and(|g| g.slot != "back")
}
/// the finished potions of rev 274 (content category potion: every other id), 1-3 doses and 4 doses
pub const POTIONS: [std::ops::RangeInclusive<u16>; 2] = [113..=193, 2428..=2450];

// ---------------------------------------------------------------- the player
/// what a bot does in the game, chosen from its combat stats and what the overlay shows (`Brain::pick_role`)
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Role {
    /// takes the enemy standard and carries it home (fast, sturdy fighters: the points)
    Runner,
    /// holds the stand room and hunts carriers of our standard
    Defender,
    /// sets barricades on the approach to our standard, burns the enemy's
    Barricader,
    /// loads and fires our catapult at the enemy's crowd
    Gunner,
    /// fights whoever is in reach (kills; the default)
    Killer,
}

/// a stair to op on a castle floor, with where it lands (Saradomin's; `stairs` mirrors them for Zamorak). The 3-long
/// stairs are anchored at the other end once mirrored (content castlewars_doors.rs2), so Zamorak's are listed.
#[derive(Debug, Clone, Copy)]
struct Stair { level: u8, at: (i32, i32), loc: u16 }
fn stairs_up(team: u8) -> [Stair; 3] {
    if team == ZAM {
        [Stair { level: 0, at: (2380, 3127), loc: 4418 }, Stair { level: 1, at: (2369, 3126), loc: 4418 }, Stair { level: 2, at: (2374, 3131), loc: 4418 }]
    } else {
        [Stair { level: 0, at: (2419, 3078), loc: 4417 }, Stair { level: 1, at: (2428, 3081), loc: 4417 }, Stair { level: 2, at: (2425, 3074), loc: 4417 }]
    }
}
/// the 1-tile top stairs going down from levels 1, 2, 3 (they mirror exactly)
fn stairs_down(team: u8) -> [Stair; 3] {
    let s = [Stair { level: 1, at: (2419, 3080), loc: LOC_TOPSTAIR }, Stair { level: 2, at: (2430, 3081), loc: LOC_TOPSTAIR }, Stair { level: 3, at: (2425, 3074), loc: LOC_TOPSTAIR }];
    s.map(|st| Stair { at: tc(team, st.at), ..st })
}
/// the supply tables (2 wide, so their anchors don't mirror): (loc, Saradomin's, Zamorak's); bandages are on level 1
pub fn table(team: u8, loc: u16) -> (i32, i32) {
    let (s, z) = match loc {
        LOC_TABLE_BANDAGES => ((2423, 3078), (2376, 3128)), LOC_TABLE_TOOLBOX => ((2429, 3075), (2370, 3131)),
        LOC_TABLE_ROCKS => ((2423, 3075), (2376, 3131)), LOC_TABLE_BARRICADES => ((2429, 3073), (2370, 3133)),
        LOC_TABLE_POTION => ((2426, 3075), (2373, 3131)), _ => ((2423, 3073), (2376, 3133)), // pickaxes
    };
    if team == ZAM { z } else { s }
}
fn standard_loc(team: u8) -> u16 { if team == SARA { LOC_SARA_STANDARD } else { LOC_ZAM_STANDARD } }
fn dropped_loc(team: u8) -> u16 { if team == SARA { LOC_SARA_DROPPED } else { LOC_ZAM_DROPPED } }
fn stand_loc(team: u8) -> u16 { if team == SARA { LOC_SARA_STAND } else { LOC_ZAM_STAND } }
fn maindoor_l(team: u8) -> u16 { if team == SARA { LOC_SARA_MAINDOOR_L } else { LOC_ZAM_MAINDOOR_L } }
fn barrier(team: u8) -> u16 { if team == SARA { LOC_SARA_SPAWNDOOR } else { LOC_ZAM_SPAWNDOOR } }
fn standard_obj(team: u8) -> u16 { if team == SARA { OBJ_SARA_STANDARD } else { OBJ_ZAM_STANDARD } }

/// One bot's Castle Wars play. It reads the game from what its client is sent and sends ordinary clicks.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Brain {
    pub role: Role,
    pub team: u8,
    /// frames of the last click and what it was (a click is resent only after `RESEND` frames without progress)
    last: u64,
    last_what: String,
    target: Option<u16>,
    pub captures: u32,
    pub deaths: u32,
    pub games: u32,
    seen_score: [u32; 2],
    /// the last frame we carried the enemy standard (the score's varp moves on the controller's next timer, 5 ticks on)
    carried_at: u64,
    /// where we stood and since which frame (a carrier that doesn't move is blocked: a barricade in its way)
    still: ((i32, i32, u8), u64),
    in_game_before: bool,
    dialog_seq: u64,
}

/// frames (≈ ticks) before an unanswered click is sent again
const RESEND: u64 = 5;

impl Default for Brain { fn default() -> Self { Brain { role: Role::Killer, team: 0, last: 0, last_what: String::new(), target: None, captures: 0, deaths: 0, games: 0, seen_score: [0; 2], carried_at: 0, still: ((0, 0, 0), 0), in_game_before: false, dialog_seq: 0 } } }

impl Brain {
    /// The role that maximises this bot's own expected points, from its stats and its side: the standard is the
    /// points (a capture scores for the team, which wins tickets), so the sturdiest bots run; fighters kill (and stop
    /// carriers); the weakest set barricades or work the catapult, where a death costs little. `slot` spreads equal
    /// bots over the roles (the bot's index among its side's arrivals: it reads the overlay's head count).
    pub fn pick_role(combat: u8, hp: u8, slot: u32) -> Role {
        if combat >= 60 && hp >= 50 { return if slot % 3 == 0 { Role::Runner } else if slot % 3 == 1 { Role::Killer } else { Role::Defender }; }
        if combat >= 35 { return if slot % 2 == 0 { Role::Killer } else { Role::Runner }; }
        if slot % 2 == 0 { Role::Barricader } else { Role::Gunner }
    }

    pub fn click(&mut self, w: &World, what: &str) -> bool {
        if self.last_what == what && w.frames < self.last + RESEND { return false; }
        self.last = w.frames;
        self.last_what = what.to_string();
        true
    }

    /// One frame. Returns a short line of what it's doing (for logs), or None when it's waiting.
    pub fn tick(&mut self, w: &World, out: &mut Out, slot: u32) -> Option<String> {
        let (x, z, level) = w.pos()?;
        let v = View::read(w);
        // a level-up box (kills give xp) or a message box: click through it; a choice box is the role's business
        if w.chat.is_some() && w.choice_options().is_none() { if self.click(w, "continue") { out.resume(); } return Some("continue".into()); }
        if v.team == 0 {
            if self.in_game_before { self.in_game_before = false; self.games += 1; }
            if in_waiting(x, z) != 0 { return None; } // waiting costs nothing: no clicks
            if in_lobby(x, z) {
                if self.click(w, "guthix") { out.op_loc(1, LOC_GUTHIX_PORTAL, GUTHIX_PORTAL.0, GUTHIX_PORTAL.1, true); }
                return Some("to the Guthix portal".into());
            }
            return Some("not at Castle Wars".into());
        }
        if !self.in_game_before || self.team != v.team {
            self.in_game_before = true;
            self.team = v.team;
            self.role = Brain::pick_role(w.combat_level(), w.base_level(3), slot);
            self.seen_score = v.score;
        }
        let team = self.team;
        let enemy = other(team);
        if my_standard(w) == enemy { self.carried_at = w.frames; }
        else if v.score_of(team) > self.seen_score[(team - 1) as usize] && self.carried_at > 0 && w.frames < self.carried_at + 20 { self.captures += 1; self.carried_at = 0; }
        self.seen_score = v.score;
        // heal: bandages under half hp
        if w.level(3) * 2 < w.base_level(3) { if let Some(s) = w.inv.first_slot(OBJ_BANDAGES) { if self.click(w, "heal") { out.op_held1(OBJ_BANDAGES, s); } } }
        // out of the spawn room first (whatever the role): the energy barrier
        if in_spawn_room(team, x, z, level) {
            if w.inv.count(OBJ_BANDAGES) < 2 && w.free_slots() > 2 {
                let t = table(team, LOC_TABLE_BANDAGES);
                if self.click(w, "bandages") { out.op_loc(1, LOC_TABLE_BANDAGES, t.0, t.1, true); }
                return Some("bandages".into());
            }
            let b = tc(team, SARA_SPAWN_BARRIER);
            if self.click(w, "barrier") { out.op_loc(1, barrier(team), b.0, b.1, true); }
            return Some("leaving the spawn room".into());
        }
        let carrying = my_standard(w);
        if (x, z, level) != self.still.0 { self.still = ((x, z, level), w.frames); }
        // a carrier that hasn't moved for 10 frames is walled in (barricades are npcs that block everyone, [BAR]): it
        // attacks the nearest one in reach, either team's (a barricade dies to any hit: content castlewars_siege.rs2)
        if carrying != 0 && w.frames > self.still.1 + 10 {
            let b = w.npcs.list.iter().filter(|n| (NPC_BARRICADE_SARA..=NPC_BARRICADE_ZAM_BURNING).contains(&n.ntype) && w.dist(n.x, n.z) <= 2).min_by_key(|n| w.dist(n.x, n.z)).copied();
            if let Some(n) = b { if self.click(w, &format!("clear {}", n.nid)) { out.op_npc(2, n.nid); } return Some("clearing a barricade in the way".into()); }
        }
        if carrying == enemy { return Some(self.carry_home(w, out, x, z, level)); }
        if carrying == team { return Some(self.carry_home(w, out, x, z, level)); } // our own: home returns it
        // a dropped enemy standard in view (the hint arrow): anyone picks it up
        if v.flag_of(enemy) == Flag::Dropped { if let Some((2..=6, hx, hz)) = w.hint { if w.dist(hx as i32, hz as i32) <= 15 && level == 0 {
            if self.click(w, "dropped") { out.op_loc(1, dropped_loc(enemy), hx as i32, hz as i32, true); }
            return Some("picking up the dropped standard".into());
        } } }
        // our standard carried by an enemy in view: everyone near goes for the carrier
        if let Some(c) = w.others.order.iter().copied().find(|p| team_of(w, *p) == enemy && standard_of(w, *p) == team) {
            if self.click(w, &format!("attack {c}")) { out.op_player(2, c); }
            return Some(format!("attacking our standard's carrier {c}"));
        }
        match self.role {
            Role::Runner => Some(self.run_for_flag(w, out, &v, x, z, level)),
            Role::Defender => Some(self.defend(w, out, x, z, level)),
            Role::Barricader => Some(self.barricade(w, out, x, z, level)),
            Role::Gunner => Some(self.gunner(w, out, x, z, level)),
            Role::Killer => Some(self.kill(w, out, x, z, level)),
        }
    }

    /// attack the nearest-in-list enemy in view (retargets when it leaves view)
    fn fight(&mut self, w: &World, out: &mut Out) -> bool {
        let enemies = players_on(w, other(self.team));
        if enemies.is_empty() { self.target = None; return false; }
        let t = match self.target { Some(t) if enemies.contains(&t) => t, _ => enemies[0] };
        self.target = Some(t);
        if self.click(w, &format!("attack {t}")) { out.op_player(2, t); }
        true
    }

    /// down a castle we're inside, to its ground floor
    fn descend(&mut self, w: &World, out: &mut Out, castle: u8, level: u8) -> String {
        let s = stairs_down(castle)[(level - 1) as usize];
        if self.click(w, &format!("down {level}")) { out.op_loc(1, s.loc, s.at.0, s.at.1, true); }
        format!("down from floor {level}")
    }
    /// up a castle from floor `level` (0..2)
    fn ascend(&mut self, w: &World, out: &mut Out, castle: u8, level: u8) -> String {
        let s = stairs_up(castle)[level as usize];
        if self.click(w, &format!("up {level}")) { out.op_loc(1, s.loc, s.at.0, s.at.1, true); }
        format!("up from floor {level}")
    }
    /// a castle's large door from outside: walk in if it's open or broken; our own we open, the enemy's we attack
    fn through_door(&mut self, w: &World, out: &mut Out, castle: u8) -> String {
        let door = tc(castle, SARA_MAINDOOR);
        let outside = tc(castle, SARA_MAINDOOR_OUT);
        let inside = tc(castle, (2427, 3086));
        let open = w.loc_changed(door.0, door.1) == Some(u16::MAX);
        if open {
            if self.click(w, "in") { out.move_click(inside.0, inside.1, true); }
            return "through the large door".into();
        }
        if w.dist(outside.0, outside.1) > 2 {
            if self.click(w, "to door") { out.move_click(outside.0, outside.1, true); }
            return "to the large door".into();
        }
        if castle == self.team {
            if self.click(w, "open door") { out.op_loc(1, maindoor_l(castle), door.0, door.1, true); }
            "opening our door".into()
        } else {
            if self.click(w, "attack door") { out.op_loc(2, maindoor_l(castle), door.0, door.1, true); }
            "breaking the enemy's door".into()
        }
    }
    fn leave_castle(&mut self, w: &World, out: &mut Out, castle: u8) -> String {
        let door = tc(castle, SARA_MAINDOOR);
        let outside = tc(castle, SARA_MAINDOOR_OUT);
        let open = w.loc_changed(door.0, door.1) == Some(u16::MAX);
        if open || castle != self.team {
            if self.click(w, "out") { out.move_click(outside.0, outside.1 + if castle == ZAM { -1 } else { 1 }, true); }
            return "out of the castle".into();
        }
        let inside = tc(castle, (2427, 3086));
        if w.dist(inside.0, inside.1) > 2 { if self.click(w, "to door in") { out.move_click(inside.0, inside.1, true); } return "to our door".into(); }
        if self.click(w, "open door") { out.op_loc(1, maindoor_l(castle), door.0, door.1, true); }
        "opening our door".into()
    }

    fn carry_home(&mut self, w: &World, out: &mut Out, x: i32, z: i32, level: u8) -> String {
        let (team, enemy) = (self.team, other(self.team));
        if in_castle(enemy, x, z, level) {
            if level > 0 { return self.descend(w, out, enemy, level); }
            return self.leave_castle(w, out, enemy);
        }
        if !in_castle(team, x, z, level) { return self.through_door(w, out, team); }
        if level < 3 { return self.ascend(w, out, team, level); }
        let st = tc(team, SARA_STAND);
        // our standard on its stand, or the empty stand: both score ([C15]: our own isn't needed)
        let on_stand = w.loc_changed(st.0, st.1);
        let loc = if on_stand == Some(stand_loc(team)) { stand_loc(team) } else { standard_loc(team) };
        if self.click(w, "score") { out.op_loc(1, loc, st.0, st.1, true); }
        "scoring".into()
    }

    fn run_for_flag(&mut self, w: &World, out: &mut Out, v: &View, x: i32, z: i32, level: u8) -> String {
        let (team, enemy) = (self.team, other(self.team));
        if in_castle(team, x, z, level) {
            if level > 0 { return self.descend(w, out, team, level); }
            return self.leave_castle(w, out, team);
        }
        if v.flag_of(enemy) != Flag::Safe {
            // a teammate has it: escort (fight whoever is near), else head for the field's middle
            if self.fight(w, out) { return "escorting".into(); }
            if self.click(w, "field") { out.move_click(FIELD.0, FIELD.1, true); }
            return "to the field".into();
        }
        if !in_castle(enemy, x, z, level) { return self.through_door(w, out, enemy); }
        if level < 3 { return self.ascend(w, out, enemy, level); }
        let st = tc(enemy, SARA_STAND);
        if self.click(w, "take") { out.op_loc(1, standard_loc(enemy), st.0, st.1, true); }
        "taking their standard".into()
    }

    fn defend(&mut self, w: &World, out: &mut Out, x: i32, z: i32, level: u8) -> String {
        let team = self.team;
        if self.fight(w, out) { return "defending".into(); }
        if !in_castle(team, x, z, level) { return self.through_door(w, out, team); }
        if level < 3 { return self.ascend(w, out, team, level); }
        "on our roof".into()
    }

    fn kill(&mut self, w: &World, out: &mut Out, x: i32, z: i32, level: u8) -> String {
        let team = self.team;
        if in_castle(team, x, z, level) {
            if level > 0 { return self.descend(w, out, team, level); }
            return self.leave_castle(w, out, team);
        }
        if self.fight(w, out) { return "fighting".into(); }
        if w.dist(FIELD.0, FIELD.1) > 6 && self.click(w, "field") { out.move_click(FIELD.0 + (self.team as i32) * 2 - 3, FIELD.1, true); }
        "to the field".into()
    }

    /// barricades on the field in front of our door; burns enemy barricades in view with a tinderbox
    fn barricade(&mut self, w: &World, out: &mut Out, x: i32, z: i32, level: u8) -> String {
        let team = self.team;
        let enemy_barricade = if team == SARA { NPC_BARRICADE_ZAM } else { NPC_BARRICADE_SARA };
        if let (Some(n), Some(s)) = (w.npcs.list.iter().find(|n| n.ntype == enemy_barricade), w.inv.first_slot(OBJ_TINDERBOX)) {
            if self.click(w, "burn") { out.op_npc_u(n.nid, OBJ_TINDERBOX, s); }
            return "burning their barricade".into();
        }
        if let Some(s) = w.inv.first_slot(OBJ_BARRICADE) {
            if !in_castle(team, x, z, level) { return self.through_door(w, out, team); }
            if level > 0 { return self.descend(w, out, team, level); }
            // inside our side door (level 0, west wall): it stops enemy runners who picklock in, and stands on no path of
            // ours (our carriers use the large door; barricades in front of it walled our own carriers out, 2026-11-27)
            let spot = tc(team, (2416 + (self.last as i32 % 2), 3073 + (self.last as i32 / 2 % 2)));
            if w.dist(spot.0, spot.1) > 1 { if self.click(w, "to spot") { out.move_click(spot.0, spot.1, true); } return "to a barricade spot".into(); }
            if self.click(w, "set up") { out.op_held1(OBJ_BARRICADE, s); }
            return "setting up a barricade".into();
        }
        // stock up in our castle: a barricade from the table (and a tinderbox once)
        if !in_castle(team, x, z, level) { return self.through_door(w, out, team); }
        if level > 0 { return self.descend(w, out, team, level); }
        if w.inv.count(OBJ_TINDERBOX) == 0 && w.chat.is_some() {
            if let Some(opts) = w.choice_options() { if let Some((c, _)) = opts.iter().find(|(_, t)| t.contains("tinderbox")) { out.if_button(*c); return "a tinderbox".into(); } }
        }
        if w.inv.count(OBJ_TINDERBOX) == 0 {
            let t = table(team, LOC_TABLE_TOOLBOX);
            if self.click(w, "toolbox") { out.op_loc(1, LOC_TABLE_TOOLBOX, t.0, t.1, true); }
            return "to the toolbox table".into();
        }
        let t = table(team, LOC_TABLE_BARRICADES);
        if self.click(w, "barricade table") { out.op_loc(1, LOC_TABLE_BARRICADES, t.0, t.1, true); }
        "a barricade from the table".into()
    }

    /// rocks from the table, then the catapult on the battlements, aimed at the field's middle
    fn gunner(&mut self, w: &World, out: &mut Out, x: i32, z: i32, level: u8) -> String {
        let team = self.team;
        if w.inv.count(OBJ_ROCK) == 0 {
            if !in_castle(team, x, z, level) { return self.through_door(w, out, team); }
            if level == 0 && self.on_battlements(x, z) {
                // no way down from the battlements but a death or the game's end (content: ours): fight from here
                if self.fight(w, out) { return "fighting from the battlements".into(); }
                return "on the battlements, out of rocks".into();
            }
            if level > 0 { return self.descend(w, out, team, level); }
            let t = table(team, LOC_TABLE_ROCKS);
            if self.click(w, "rocks") { out.op_loc(1, LOC_TABLE_ROCKS, t.0, t.1, true); }
            return "rocks from the table".into();
        }
        // the battlements are bridged tiles: server level 0, reached by the linked stair inside the castle
        if !self.on_battlements(x, z) {
            if !in_castle(team, x, z, level) { return self.through_door(w, out, team); }
            if level > 0 { return self.descend(w, out, team, level); }
            let (loc, at) = if team == SARA { (4419, (2417, 3074)) } else { (4420, (2382, 3131)) };
            if self.click(w, "to battlements") { out.op_loc(1, loc, at.0, at.1, true); }
            return "up to the battlements".into();
        }
        if w.count_dialog_seq > self.dialog_seq && self.last_what.starts_with("aim") {
            // the two prompts: X then Y (the field's middle, 13 by 15 from our catapult)
            let n = if self.last_what == "aim" { 13 } else { 15 };
            out.resume_count(n);
            self.dialog_seq = w.count_dialog_seq;
            self.last_what = if n == 13 { "aim y".into() } else { "aimed".into() };
            self.last = w.frames;
            return "aiming".into();
        }
        if self.last_what.starts_with("aim") && w.frames < self.last + 8 { return "aiming".into(); }
        let c = tc(team, (2413, 3088));
        let (c, loc) = if team == SARA { (c, LOC_SARA_CATAPULT) } else { ((2384, 3117), LOC_ZAM_CATAPULT) };
        let from = tc(team, (2416, 3089));
        if self.click(w, "catapult") { out.op_loc_from(1, loc, c.0, c.1, from, true); self.last_what = "aim".into(); self.dialog_seq = w.count_dialog_seq; }
        "firing the catapult".into()
    }
    fn on_battlements(&self, x: i32, z: i32) -> bool { let (x, z) = tc(self.team, (x, z)); ((2411..=2416).contains(&x) && (3072..=3091).contains(&z)) || ((2411..=2425).contains(&x) && (3087..=3091).contains(&z)) }
}

// ---------------------------------------------------------------- a game trip from any job (control "castlewars")
/// One trip: control `"castlewars": ["Gus Steel", {"bot": "Oak Wood", "tag": "r2", "sworn": true}]` (default: none, so
/// off). Each entry sends that bot, whatever its job, on one game: it leaves its job at a safe moment, fetches a Ring of
/// Duelling from its nearest bank if it holds none (the lobby can't be reached on foot), rings to the lobby, banks at the
/// lobby chest what may not go in, takes the Guthix portal, plays one game for its own points, banks its tickets, rings
/// back and walks to where it left its job; then its job's planner resumes. A finished key (bot + tag) is kept in
/// `.tui/castlewars.json`, so a re-read control file never runs it twice. A sworn Unbanked (oath labels, or `"sworn":
/// true` for a test run) never opens a bank: it goes only if what it carries may go in ([OSW]: potions, runes, combat
/// gear, no capes, no food, no coins) and it has a free slot for the tickets ([OSW]: "Players will not receive tickets
/// if they have no available inventory slots"); otherwise it says why (CASTLEWARS SKIP) and stays at its job.
#[derive(Debug, Clone, PartialEq)]
pub struct TripEntry { pub bot: String, pub tag: String, pub sworn: bool }
impl TripEntry { pub fn key(&self) -> String { format!("{}#{}", self.bot.to_lowercase(), self.tag) } }

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Stage { Ring, ToLobby, Lobby, Play, Tickets, Banked, Home }

#[derive(Debug, Clone)]
struct Trip { key: String, sworn: bool, home: (u8, i32, i32), stage: Stage, brain: Brain, start: std::time::Instant, played: bool, ring_tried: bool, tickets0: u32, said: String,
    /// the game-over payout message seen (the tickets land in the same tick as the teleport to the lobby), and when it ended
    paid: bool, over: Option<std::time::Instant>,
    /// a game was too far on to earn tickets: wait in the lobby until this, then go in for the next one
    rejoin: Option<std::time::Instant>,
    /// lobby-chest deposits tried for what may not go in (a bank that won't take them ends the trip)
    deposits: u32 }

/// a whole trip (ring, travel, waiting up to a game's length, the game, the way home) is abandoned after this
pub const TRIP_MAX: std::time::Duration = std::time::Duration::from_secs(60 * 60);
const TRIP_DONE_PATH: &str = ".tui/castlewars.json";
static TRIP_ENTRIES: std::sync::Mutex<Vec<TripEntry>> = std::sync::Mutex::new(Vec::new());
static TRIP_DONE: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<String>>> = std::sync::LazyLock::new(|| {
    std::sync::Mutex::new(std::fs::read_to_string(TRIP_DONE_PATH).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
});
static TRIPS: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, Trip>>> = std::sync::LazyLock::new(Default::default);

/// the content's wait between games and the minutes in a game that earn tickets (castlewars.constant)
pub const WAIT_MINUTES: u32 = 2;
pub const TICKET_MINUTES: u32 = 15;
/// the Ring of Duelling (8 charges down to 1): rubbed from the inventory, it is the way to the lobby and back
pub const RINGS: [u16; 8] = [2552, 2554, 2556, 2558, 2560, 2562, 2564, 2566];
/// a trip rubs it twice (to the lobby, and back to the Duel Arena: the lobby has no way out on foot), so it needs a ring
/// with 2 charges or more in the inventory (a worn ring can't be rubbed in 274: opheld4)
pub const TRIP_RINGS: [u16; 7] = [2552, 2554, 2556, 2558, 2560, 2562, 2564];
pub fn ring_held(w: &World) -> bool { TRIP_RINGS.iter().any(|r| w.inv.count(*r) > 0) }

pub fn parse_control(v: &serde_json::Value) -> Vec<TripEntry> {
    v.as_array().map(|a| a.iter().filter_map(|e| match e {
        serde_json::Value::String(n) => Some(TripEntry { bot: n.clone(), tag: String::new(), sworn: false }),
        _ => Some(TripEntry { bot: e["bot"].as_str()?.to_string(), tag: e["tag"].as_str().unwrap_or("").to_string(), sworn: e["sworn"].as_bool().unwrap_or(false) }),
    }).collect()).unwrap_or_default()
}
pub fn set_control(v: &serde_json::Value) { *TRIP_ENTRIES.lock().unwrap() = parse_control(v); }
fn trip_done(key: &str) -> bool { TRIP_DONE.lock().unwrap().contains(key) }
fn mark_trip_done(key: &str) {
    let mut d = TRIP_DONE.lock().unwrap();
    d.insert(key.to_string());
    if let Ok(t) = serde_json::to_string(&*d) { let _ = std::fs::write(TRIP_DONE_PATH, t); }
}
/// this bot is on a Castle Wars trip (or has one waiting to start)
pub fn on_trip(name: &str) -> bool { TRIPS.lock().unwrap().contains_key(name) }

/// the trip's line for the status page: "castlewars <stage>: <what the brain does>"
pub fn trip_state(name: &str) -> String {
    TRIPS.lock().unwrap().get(name).map(|t| format!("castlewars {:?}: {}", t.stage, t.said)).unwrap_or_default()
}

/// what may not go in, from what the bot carries (`allowed_in`)
pub fn banned(w: &World) -> Vec<u16> {
    let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !allowed_in(*o)).collect();
    v.sort();
    v.dedup();
    v
}

/// One think. True while a trip owns the bot (the caller skips its job's planner); false when there is none, or when
/// the trip just ended (the job resumes this think). `safe`: the job is at a point it can leave (not mid-trade).
pub fn trip_tick(name: &str, w: &mut World, out: &mut Out, exec: &mut crate::exec::Exec, sh: &std::sync::Arc<std::sync::Mutex<crate::army::Shared>>, safe: bool) -> bool {
    use crate::exec::{Action, BankOp};
    use crate::webwalk::render::Goal;
    let Some((x, z, level)) = w.pos() else { return on_trip(name) };
    // lock order: Shared before TRIPS, never the other way (rcarmy reads trip_state under Shared). The trip's lines are
    // collected here and sent to Shared once TRIPS is released (`Lines` drops after `trips`: declared first).
    let sworn_label = crate::oath::sworn(&sh.lock().unwrap(), name);
    struct Lines<'a> { name: &'a str, sh: &'a std::sync::Arc<std::sync::Mutex<crate::army::Shared>>, v: std::cell::RefCell<Vec<String>> }
    impl Drop for Lines<'_> { fn drop(&mut self) { let v = self.v.take(); if !v.is_empty() { let mut s = self.sh.lock().unwrap(); for l in v { s.event(format!("{}: {l}", self.name)); } } } }
    let lines = Lines { name, sh, v: Default::default() };
    let event = |m: String| lines.v.borrow_mut().push(m);
    let mut trips = TRIPS.lock().unwrap();
    if !trips.contains_key(name) {
        let entry = TRIP_ENTRIES.lock().unwrap().iter().find(|e| e.bot.eq_ignore_ascii_case(name) && !trip_done(&e.key())).cloned();
        let Some(e) = entry else { return false };
        // (not in the first frames after a login: the inventory isn't sent yet, and "no ring" would be a false skip)
        if !safe || w.frames < 20 || w.chat.is_some() || w.main_if.is_some() || exec.in_dialog() { return false; }
        let sworn = e.sworn || sworn_label;
        exec.set(vec![]);
        let t = Trip { key: e.key(), sworn, home: (level, x, z), stage: Stage::Ring, brain: Brain::default(), start: std::time::Instant::now(), played: false, ring_tried: false, tickets0: w.inv.count(OBJ_TICKET), said: String::new(), paid: false, over: None, rejoin: None, deposits: 0 };
        trips.insert(name.to_string(), t);
        event(format!("CASTLEWARS: leaving its job at ({x},{z},{level}) for a game{}", if sworn { " (sworn Unbanked: no bank)" } else { "" }));
    }
    let t = trips.get_mut(name).unwrap();
    // a trip ends: done (or skipped), the job resumes from here; a skip away from home first travels home
    let finish = |t: &Trip, trips: &mut std::collections::HashMap<String, Trip>, line: String| { mark_trip_done(&t.key); event(line); trips.remove(name); };
    if t.start.elapsed() > TRIP_MAX && t.stage != Stage::Home {
        event(format!("CASTLEWARS STUCK: trip over {} min at stage {:?} ({x},{z},{level}); going back to its job", TRIP_MAX.as_secs() / 60, t.stage));
        t.stage = Stage::Home;
        exec.set(vec![]);
    }
    // the messages are the trip's while it owns the bot (the job's logger would read a safe Castle Wars death as DIED)
    for m in w.messages.drain(..) {
        if m.contains("you are dead") { t.brain.deaths += 1; if !in_arena(x, z) && !in_tunnels(x, z) { event(format!("CASTLEWARS: died outside the arena at ({x},{z},{level}), stage {:?}", t.stage)); } }
        // content cw_game_over: one of these follows "The game is over"
        if m.contains("Castle Wars ticket") || m.contains("long enough to earn tickets") || m.contains("no room for your tickets") { t.paid = true; }
    }
    if exec.busy() { let _ = exec.tick(w, out); return true; }
    let v = View::read(w);
    match t.stage {
        Stage::Ring => {
            // the checks before leaving: what it carries, a slot for the tickets, the ring
            let bad = banned(w);
            let full = w.free_slots() == 0 && w.inv.count(OBJ_TICKET) == 0;
            if t.sworn && !bad.is_empty() {
                let t = t.clone();
                finish(&t, &mut trips, format!("CASTLEWARS SKIP: sworn Unbanked carrying {bad:?}, which may not go in ([OSW]: potions, runes and combat gear only), and it never banks: hand them to Oathbreaker first"));
                return false;
            }
            if t.sworn && full {
                let t = t.clone();
                finish(&t, &mut trips, "CASTLEWARS SKIP: sworn Unbanked with no free slot: no tickets would be paid ([OSW]), and it never banks".into());
                return false;
            }
            if !ring_held(w) {
                if t.sworn || t.ring_tried {
                    let why = if t.sworn { "a sworn Unbanked can't fetch one from a bank" } else { "none in its bank" };
                    let line = format!("CASTLEWARS SKIP: no Ring of Duelling with 2 charges ({why}); the lobby can't be reached on foot, nor left");
                    // back to the job first if the bank trip took it away
                    if t.ring_tried && (level != t.home.0 || w.dist(t.home.1, t.home.2) > 3) { event(line); t.stage = Stage::Home; return true; }
                    let t = t.clone();
                    finish(&t, &mut trips, line);
                    return false;
                }
                t.ring_tried = true;
                let b = crate::chatmarket::bank_booth(crate::chatmarket::nearest_bank_to(t.home.1, t.home.2));
                // one ring, the least-charged first (a full ring is worth more banked)
                // banks are per account, so any booth reaches the ring wherever the job banked it
                let ops: Vec<BankOp> = TRIP_RINGS.iter().rev().map(|r| BankOp::WithdrawOne(*r)).collect();
                event(format!("CASTLEWARS: no Ring of Duelling held: to the bank at ({},{}) for one", b.1, b.2));
                exec.set(vec![Action::Travel(Goal::near(0, b.1, b.2, 3)), Action::BankOps { booth: b, ops, timeout: 60 }]);
                let _ = exec.tick(w, out);
                return true;
            }
            t.stage = Stage::ToLobby;
            true
        }
        Stage::ToLobby => {
            if in_lobby(x, z) || in_waiting(x, z) != 0 || v.team != 0 { t.stage = Stage::Lobby; return true; }
            exec.set(vec![Action::Travel(Goal::near(0, LOBBY.0, LOBBY.1, 3))]);
            let _ = exec.tick(w, out);
            true
        }
        Stage::Lobby => {
            // the lobby chest takes what may not go in (a sworn member carries nothing banned: checked before it left)
            if in_lobby(x, z) && v.team == 0 && !t.sworn {
                let bad = banned(w);
                if !bad.is_empty() {
                    t.deposits += 1;
                    if t.deposits > 3 {
                        event(format!("CASTLEWARS SKIP: the lobby chest didn't take {bad:?} in 3 tries; back to its job"));
                        t.stage = Stage::Home;
                        return true;
                    }
                    exec.set(vec![Action::BankOps { booth: (LOC_BANKCHEST, BANKCHEST.0, BANKCHEST.1), ops: bad.iter().map(|o| BankOp::DepositAll(*o)).collect(), timeout: 30 }]);
                    let _ = exec.tick(w, out);
                    return true;
                }
            }
            if !t.sworn && t.deposits > 0 { event(format!("CASTLEWARS: the lobby chest took what may not go in; carrying {:?}", w.inv.slots.iter().flatten().collect::<Vec<_>>())); }
            t.stage = Stage::Play;
            true
        }
        Stage::Play => {
            if v.team != 0 { t.played = true; }
            if t.played && v.team == 0 && in_lobby(x, z) {
                // the payout lands in the same tick as the teleport: wait for its message (10 s at most)
                let over = *t.over.get_or_insert_with(std::time::Instant::now);
                if !t.paid && over.elapsed() < std::time::Duration::from_secs(10) { return true; }
                // the tickets' inventory update follows the message: give it 3 s to land
                if w.inv.count(OBJ_TICKET) == t.tickets0 && over.elapsed() < std::time::Duration::from_secs(3) { return true; }
                event(format!("CASTLEWARS: game over: role {:?}, captures {}, deaths {}, tickets {} -> {}", t.brain.role, t.brain.captures, t.brain.deaths, t.tickets0, w.inv.count(OBJ_TICKET)));
                t.stage = Stage::Tickets;
                return true;
            }
            // [OSW]: tickets need 15 minutes in the game. A waiting room shows the minutes to the next game (the running
            // game's minutes plus the 2 between games), and a spot can open mid-game at any moment: with too little of
            // the running game left to earn tickets, a bot playing for its own points steps out and comes back for the
            // next one (ours: the choice; the rule is today's)
            if !t.played && v.waiting != 0 && v.minutes > WAIT_MINUTES && v.minutes - WAIT_MINUTES < TICKET_MINUTES + 1 {
                let back = v.minutes.saturating_sub(WAIT_MINUTES);
                t.rejoin = Some(std::time::Instant::now() + std::time::Duration::from_secs(back as u64 * 60));
                t.said = format!("a game {back} min from its end: out until the next one");
                let (loc, at) = if v.waiting == SARA { (LOC_SARA_WAIT_EXIT, SARA_WAIT_EXIT) } else { (LOC_ZAM_WAIT_EXIT, ZAM_WAIT_EXIT) };
                if t.brain.click(w, "wait exit") { out.op_loc(1, loc, at.0, at.1, true); }
                return true;
            }
            if !t.played && in_lobby(x, z) && t.rejoin.is_some_and(|r| std::time::Instant::now() < r) { return true; }
            // away from Castle Wars mid-trip (a death outside, a random event's teleport): the ring step again, or home
            if !at_castle_wars(x, z) {
                event(format!("CASTLEWARS: away from Castle Wars at ({x},{z},{level}) (played {}): {}", t.played, if t.played { "home" } else { "the ring step again" }));
                t.stage = if t.played { Stage::Home } else { Stage::Ring };
                return true;
            }
            let slot = name.bytes().fold(0u32, |a, c| a.wrapping_mul(31).wrapping_add(c as u32));
            if let Some(l) = t.brain.tick(w, out, slot) { t.said = l; }
            true
        }
        Stage::Tickets => {
            // tickets go to the bank like any loot (memory: bank-non-essentials); a sworn member keeps them (untradeable)
            if !t.sworn && w.inv.count(OBJ_TICKET) > 0 && in_lobby(x, z) {
                exec.set(vec![Action::BankOps { booth: (LOC_BANKCHEST, BANKCHEST.0, BANKCHEST.1), ops: vec![BankOp::DepositAll(OBJ_TICKET)], timeout: 30 }]);
                let _ = exec.tick(w, out);
            }
            if t.stage == Stage::Tickets && !t.sworn { t.stage = Stage::Banked; return true; }
            t.stage = Stage::Home;
            true
        }
        Stage::Banked => {
            event(format!("CASTLEWARS: tickets banked at the lobby chest; carrying {:?}", w.inv.slots.iter().flatten().collect::<Vec<_>>()));
            t.stage = Stage::Home;
            true
        }
        Stage::Home => {
            let (hl, hx, hz) = t.home;
            if level == hl && w.dist(hx, hz) <= 3 {
                let line = if t.played { format!("CASTLEWARS DONE: back at its job ({hx},{hz},{hl}) after {} min", t.start.elapsed().as_secs() / 60) }
                    else { format!("CASTLEWARS: back at its job ({hx},{hz},{hl}) without a game") };
                let t = t.clone();
                finish(&t, &mut trips, line);
                return false;
            }
            exec.set(vec![Action::Travel(Goal::near(hl, hx, hz, 2))]);
            let _ = exec.tick(w, out);
            true
        }
    }
}
