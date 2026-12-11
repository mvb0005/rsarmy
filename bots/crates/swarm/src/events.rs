//! Random events ("macro events", content/scripts/macro events/), handled the way a player would.
//! Every bot gets them: the engine rolls an event every 5 min (4%, or 8% when standing still: the crafter).
//! - Mysterious Old Man / Genie / Drunken Dwarf follow you and call your name; ignore them 3 times and the Old Man
//!   teleports you somewhere random (Yanille, Ardougne, …) and the Dwarf attacks. → talk to the one calling *our* name.
//! - Old Man variants teleport you straight into the Maze (reach the shrine: precomputed one-way-door routes,
//!   tools/gen-maze.mts) or the Mime stage (copy the mime's emote 4 times via the macro_mime_emotes chat).
//! - Rock Golem ("flee human!") spawns next to a miner and attacks; Swarm attacks anyone. → leave via the mine portal.
use crate::exec::{Action, Cond};
use crate::world::{Region, World};
use std::time::{Duration, Instant};

pub const NPC_OLD_MAN: u16 = 410;
pub const NPC_GENIE: u16 = 409;
pub const NPC_DWARF: u16 = 956;
pub const NPC_SWARM: u16 = 411;
/// Triffid (macro_triffidseed / _angry): springs up next to a player and attacks with poison (killed Runelord in the altar)
pub const NPC_TRIFFIDS: [u16; 2] = [407, 408];
/// macro_triffidseed_angry: hostile, poison 10; flees on sight, 20 tiles
pub const NPC_ANGRY_TRIFFID: u16 = 408;
/// macro_triffidseed ("Strange plant"): harmless; its target picks the fruit (op1) and the event ends. Ignored for
/// ~54 s it turns into 408 (hostile, poison 10). content: macro_event_triffid.rs2
pub const NPC_PLANT: u16 = 407;
pub const OBJ_TRIFFID_FRUIT: u16 = 464;
pub const NPC_GOLEMS: [u16; 6] = [413, 414, 415, 416, 417, 418];
pub const NPC_MIME: u16 = 1056;
/// macro_<ore>rock1/2 (exploding rock, loc.pack 2119..2138): the 5th swing deals 10 damage
pub const GAS_LOCS: std::ops::RangeInclusive<u16> = 2119..=2138;
/// skill-event guardians that attack their target, scaled to its combat level (content: macro events/configs/antimacro.npc;
/// level-1 versions: 20-25 hp, attack/strength 9 — they kill a level-3 bot). Only the target can fight them
/// ("It's not after you.", player_combat.rs2), so the counter is to walk off: they leash at maxrange 5 and despawn.
/// Generated: bots/data/guardians.json (bots/tools/gen-guardians.py: every macro_* npc with op2=Attack, from content). Families:
/// river troll (fishing), zombie, shade (prayer: Sol Steel died to 428), watchman, tree spirit/dryhad (woodcutting), golem (mining).
/// The swarm and angry triffid carry the op too but keep their own handling (not guardians here).
pub fn is_guardian(t: u16) -> bool {
    static IDS: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    let ids = IDS.get_or_init(|| serde_json::from_str(include_str!("../../../data/guardians.json")).expect("guardians.json"));
    t != NPC_SWARM && !NPC_TRIFFIDS.contains(&t) && ids.contains(&t)
}
/// every random-event npc (their owner is tracked fleet-wide: army::events_observe)
pub fn is_event_npc(t: u16) -> bool { [NPC_OLD_MAN, NPC_GENIE, NPC_DWARF, NPC_SWARM, NPC_MIME].contains(&t) || NPC_TRIFFIDS.contains(&t) || NPC_GOLEMS.contains(&t) || is_guardian(t) }
pub const IF_MIME_EMOTES: u16 = 6543;
/// mime npc anims in content order (macro_event_mime.rs2 %npc_int 0..7) → button macro_mime_emotes:com_(2+i)
pub const MIME_ANIMS: [u16; 8] = [860, 857, 861, 866, 1130, 1129, 1128, 1131];
pub const COM_MIME_FIRST: u16 = 6546;
/// Strange box (macro_event_strange_box.rs2): an untradeable, undroppable box that replicates until solved.
/// Open it (opheld1) → macro_cube shows 3 shape objs + "What colour is the <shape>?" / "Which shape is <colour>?"
pub const OBJ_STRANGE_BOX: u16 = 3062;
pub const IF_CUBE: u16 = 6554;
pub const COM_CUBE_MODELS: [u16; 3] = [6555, 6557, 6559]; // center, side, top (answers are in the same order)
pub const COM_CUBE_QUESTION: u16 = 6561;
pub const COM_CUBE_ANSWER_BUTTON1: u16 = 6562;
pub const COM_CUBE_ANSWER_TEXT1: u16 = 6565;
const CUBE_SHAPES: [&str; 5] = ["Triangle", "Square", "Circle", "Star", "Halfmoon"];
const CUBE_COLOURS: [&str; 3] = ["Red", "Blue", "Yellow"];
/// macro_cube_<colour><shape> objs are 3063 + 2*(shape*3 + colour) (certs interleaved)
fn cube_obj(o: u16) -> Option<(&'static str, &'static str)> {
    let k = o.checked_sub(3063)?;
    if k % 2 != 0 || k / 2 >= 15 { return None; }
    let k = (k / 2) as usize;
    Some((CUBE_SHAPES[k / 3], CUBE_COLOURS[k % 3]))
}
/// index (0..3) of the right answer box
pub fn cube_answer(w: &World) -> Option<usize> {
    let q = w.texts.get(&COM_CUBE_QUESTION)?;
    let models: Vec<(&str, &str)> = COM_CUBE_MODELS.iter().map(|c| w.if_objects.get(c).and_then(|o| cube_obj(*o))).collect::<Option<_>>()?;
    let want = if let Some(shape) = q.strip_prefix("What colour is the ").and_then(|r| r.strip_suffix('?')) {
        models.iter().find(|(s, _)| s.eq_ignore_ascii_case(shape))?.1
    } else if let Some(col) = q.strip_prefix("Which shape is ").and_then(|r| r.strip_suffix('?')) {
        models.iter().find(|(_, c)| c.eq_ignore_ascii_case(col))?.0
    } else { return None };
    (0..3).find(|i| w.texts.get(&(COM_CUBE_ANSWER_TEXT1 + *i as u16)).is_some_and(|t| t.eq_ignore_ascii_case(want)))
}
pub const LOC_MAZE_SHRINE: (u16, i32, i32) = (3634, 2911, 4575);
pub const MAZE_STARTS: [(i32, i32); 4] = [(2891, 4597), (2933, 4597), (2933, 4555), (2891, 4555)];
/// routes.json "_maze" (tools/gen-maze.mts): each maze tile's room (tiles joined by plain walking: rows[z - z0][x - x0],
/// a char of MAZE_ROOM_CHARS), and per room the maze route and its waypoint in that room to resume from
struct MazeMap { x0: i32, z0: i32, rows: Vec<Vec<u8>>, resume: Vec<(String, i32, i32)> }
const MAZE_ROOM_CHARS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
fn maze_map() -> Option<&'static MazeMap> {
    static M: std::sync::OnceLock<Option<MazeMap>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let t = ["bots/data/routes.json", concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/routes.json")].iter().find_map(|p| std::fs::read_to_string(p).ok())?;
        let v: serde_json::Value = serde_json::from_str(&t).ok()?;
        let m = &v["_maze"];
        Some(MazeMap { x0: m["x0"].as_i64()? as i32, z0: m["z0"].as_i64()? as i32,
            rows: m["rows"].as_array()?.iter().map(|r| r.as_str().map(|s| s.as_bytes().to_vec())).collect::<Option<_>>()?,
            resume: m["resume"].as_array()?.iter().map(|e| Some((e[0].as_str()?.to_string(), e[1].as_i64()? as i32, e[2].as_i64()? as i32))).collect::<Option<_>>()? })
    }).as_ref()
}
/// Where to go on from (x, z) in the maze: the route, and its waypoint in our room to walk to first (a plain walk; the
/// exact route then resumes on that tile). None off the table (or a routes.json without "_maze").
pub fn maze_resume(x: i32, z: i32) -> Option<(&'static str, i32, i32)> {
    let m = maze_map()?;
    let c = *m.rows.get(usize::try_from(z - m.z0).ok()?)?.get(usize::try_from(x - m.x0).ok()?)?;
    let (route, rx, rz) = m.resume.get(MAZE_ROOM_CHARS.iter().position(|a| *a == c)?)?;
    Some((route.as_str(), *rx, *rz))
}

#[derive(Default)]
pub struct EventCtl {
    /// the crafter: a strange plant on a tile beside his own is picked in a free tick of his trade cycle
    /// (army::crafter_plant_due), never by a plan that stands him beside it while it ripens (31 s idle, 2026-12-01)
    pub defer_plants: bool,
    /// a trade is on (window open, between its screens, or just closed): the crafter's blind craft is in flight, so event actions wait (cube, calls)
    pub trade_hot: bool,
    /// npc index we're answering, and when we last started talking to one
    talked: Vec<(u16, Instant)>,
    /// event npcs that called our name (nid, type, when): kept 60 s until the talk is ordered and not cancelled (a desk trade opening cancelled Talc's talk and the dwarf turned angry, 2026-11-24)
    called: Vec<(u16, u16, Instant)>,
    in_maze: bool,
    fled: Option<Instant>,
    /// flee episode: where the hostile first stood, when we last fled, how many tries (the direction must not flip as the npc circles us)
    flee_ep: Option<(i32, i32, Instant, usize)>,
    /// the tile the last flee walked to, and when: a walk there that times out (a wall short of it) is a flee that ended
    /// short, not a failure of the bot's job (flee_ended_short)
    flee_to: Option<(i32, i32, Instant)>,
    /// set by the caller each think: this job leaves any npc that attacks it, not only random-event npcs (gather and
    /// non-combat jobs, army::Job::flees_attackers). Fighting jobs (Duelist, Buyer, questing Steels) leave it off.
    pub flee_attackers: bool,
    /// set by the caller each think: a gather / non-combat job (flee_attackers) that isn't a Thief (a death is its heal):
    /// poisoned within reach of death, it stops working and cures, eats or rests it out (survive::poison_peril)
    pub poison_care: bool,
    /// set by the caller each think: a Miner, whose Aubury teleport (op4) is the escape from his mugger (npc 175), not a 20-tile walk
    pub mugger_teleport: bool,
    mugger_tp_since: Option<Instant>,
    /// the last cure/eat sent, and the rest started for a poison with its timeout in seconds (one each, not one per think)
    poison_ate: Option<Instant>,
    poison_rest: Option<(Instant, u64)>,
    poison_bank: Option<Instant>,
    /// the npc our running action works (a pickpocket mark, an attack target) and when we last saw it so (note_target):
    /// never fled from. A failed pickpocket stuns and hits us, and the mark keeps facing us after the op ends
    engaged: Option<(u16, Instant)>,
    /// an ordinary attacker we just fled: (npc type, x, z). The caller drains it to mark the work locs there bad
    pub fled_from: Option<(u16, i32, i32)>,
    mime_emote: Option<usize>,
    /// the plant we last logged as 'within 2 tiles but not our turn' (once per plant)
    plant_skip_logged: Option<u16>,
    hurt_logged: Option<Instant>,
    ev_near_logged: Option<Instant>,
    mime_anim_n: u32,
    mime_last_click: Option<Instant>,
    cube_last: Option<Instant>,
    cube_since: Option<Instant>,
    cube_diag: Option<Instant>,
    /// strange plants that answered "It's not here for you." (someone else's event)
    /// + when: kept 5 min (a plant lives ~54 s, then turns hostile), not "while in view". Dropping it the moment the plant
    /// left our npc list re-picked it the next time it showed: Ivo Steel "It's not here for you." over and over (2026-11-19)
    plant_not_ours: Vec<(u16, Instant)>,
    plant_try: Option<(u16, Instant)>,
    /// our plant, tried too early ("The fruit isn't ready to be picked yet..."): (nid, first told): stay beside it and retry until it is picked
    /// or turns hostile (~56 s after it springs)
    plant_wait: Option<(u16, Instant)>,
    /// event npcs this bot found to be its own (called by name, fruit picked): reported to the fleet registry
    pub claims: Vec<(u16, &'static str)>,
    /// plants: "not here for you" answers, and plants we're trying now (one bot at a time, fleet-wide)
    pub not_mine: Vec<u16>,
    pub trying: Vec<u16>,
    /// lost pickaxe: when we started on it (a head we can't reach in 30 s is given up: drop the handle, get a new pickaxe)
    pickaxe_since: Option<Instant>,
    house_last: Option<Instant>,
    loot_last: Option<Instant>,
    loot_target: Option<(i32, i32, u16)>,
    pub log: Vec<String>,
}

/// an ordinary npc counts as attacking us when we lost hitpoints this recently (it hits every ~4 ticks)
const ATTACK_SECS: u64 = 6;
/// Aubury's mugger (npc 175, max hit 1, wander 12 around 3249,3391): fleeing it in circles beside Aubury's door cost Galena
/// 8 hp over 60 s and a death (2026-11-22); at the door the plan's one-click teleport is the escape, so it isn't fled there
const NPC_MUGGER: u16 = 175;
/// any mugger hit now flees, 20 tiles (Siv Coral, Cy Amber, Una Galena died there at hp 10 to 0 with the 6-hp threshold, 2026-11-25)
/// How far from an npc's SW tile its attack lands, plus a tile of slack (it may have stepped since the hit): its reach
/// (config attackrange with an ai_applayer2 handler, else 1) + size - 1 + 1, from bots/data/danger-npcs.json
/// (gen-danger-npcs.py). Melee 2, dark wizards 6 (attackrange 5: Vic Smith died at Draynor trees, hurt from 4 tiles with
/// no flee, 2026-11-22). An npc missing there is taken for melee.
fn attack_reach(ntype: u16) -> i32 {
    static REACH: std::sync::OnceLock<std::collections::HashMap<u16, i32>> = std::sync::OnceLock::new();
    let m = REACH.get_or_init(|| {
        let raw: std::collections::HashMap<String, serde_json::Value> = serde_json::from_str(include_str!("../../../data/danger-npcs.json")).expect("danger-npcs.json");
        raw.iter().filter_map(|(k, v)| Some((k.parse().ok()?, (v[5].as_i64()? + v[6].as_i64()? - 1) as i32))).collect()
    });
    m.get(&ntype).copied().unwrap_or(1) + 1
}
/// the npc we worked (a pickpocket mark) is never taken for an attacker this long after the op
const ENGAGED_FOR: Duration = Duration::from_secs(30);

/// event rewards with no use to the army: dropped so loads stay full (drunken dwarf, old man gift, triffid)
pub const JUNK: [u16; 5] = [1971 /* kebab */, 1917 /* beer */, 1969 /* spinach roll */, 405 /* casket */, OBJ_TRIFFID_FRUIT];
pub const OBJ_GENIE_LAMP: u16 = 2528;
pub const IF_XPLAMP: u16 = 2808;
/// xplamp:prayer (pack/interface.pack 2818): every lamp goes to Prayer (user, 2026-11-22: the Steels need 43 for the
/// protection prayers, and no skill has a better use; Runelord's Runecraft is 99)
const XPLAMP_PRAYER: u16 = 2818;
const XPLAMP_CONFIRM: u16 = 2831;
pub const OBJ_PICKAXE_HANDLE: u16 = 466;
/// macro_<metal>_pickaxehead, bronze..rune (the lost-pickaxe event throws it up to 7 tiles away)
pub const PICKAXE_HEADS: [u16; 6] = [480, 482, 484, 486, 488, 490];
const WEARPOS_RHAND: usize = 3;
/// the Mime event's costume reward (macro_mime_mask..boots): never worn, dropped
pub const MIME_COSTUME: [u16; 5] = [3057, 3058, 3059, 3060, 3061];
/// what the lost-axe event leaves: macro_hatchethandle, the broken hatchets (494..506 even) and the hatchet heads (508..520 even);
/// dropped once the bot holds a working axe
pub const AXE_PARTS: [u16; 15] = [492, 494, 496, 498, 500, 502, 504, 506, 508, 510, 512, 514, 516, 518, 520];
/// the junk item to drop now: JUNK and the mime costume always, axe leftovers while a working axe is carried or wielded
pub(crate) fn junk_to_drop(w: &World, keep: &[u16]) -> Option<(u16, usize)> {
    let axe = crate::fleet::AXES.iter().any(|a| w.has(*a) || w.worn.slots.iter().flatten().any(|(o, _)| o == a));
    JUNK.iter().chain(MIME_COSTUME.iter()).chain(AXE_PARTS.iter().filter(|_| axe)).filter(|o| !keep.contains(o)).find_map(|o| w.inv.first_slot(*o).map(|s| (*o, s)))
}

/// A flee direction must not head toward the npc that hurts us: the ring is rotated per try around the episode's first origin, and Edda Thatch's
/// tries 8-10 ran (-1,-1) into the river troll standing south of her (2997,3172 vs 2997,3173), 10 flees on one tile, died (2026-11-24).
fn flee_away(rx: i32, rz: i32, to_npc: (i32, i32)) -> bool { rx * to_npc.0 + rz * to_npc.1 <= 0 }

/// A flee target on land: for each ring direction (in order, those `ok` first) the nearest tile to `src + dir * far` that the server's own
/// move-click BFS can reach (its closest-approach rule: sea and walls are replaced by the nearest reachable tile within 10), kept if it is
/// at least half the wanted distance away and farther from the hostile than we are. None of them: the reachable tile farthest from the hostile.
/// One BFS per direction, no route render.
fn flee_tile<M: crate::webwalk::pathfinder::Flags + ?Sized>(m: &M, level: u8, src: (i32, i32), dirs: &[(i32, i32)], far: i32, hostile: (i32, i32), ok: impl Fn(&(i32, i32)) -> bool, end_ok: impl Fn((i32, i32)) -> bool) -> Option<(i32, i32)> {
    thread_local! { static PF: std::cell::RefCell<crate::webwalk::pathfinder::PathFinder> = std::cell::RefCell::new(crate::webwalk::pathfinder::PathFinder::new()); }
    let cheb = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs().max((a.1 - b.1).abs());
    let (here, mut best): (i32, Option<((i32, i32), i32)>) = (cheb(src, hostile), None);
    let ends: Vec<((i32, i32), bool)> = dirs.iter().map(|d| {
        let nominal = (src.0 + d.0 * far, src.1 + d.1 * far);
        let end = PF.with(|p| p.borrow_mut().move_click(m, level, src, nominal)).last().copied().unwrap_or(src);
        // (a "good" end is also one the bot can leave again: never a pocket walled in by hostile reach)
        (end, ok(d) && end_ok(end))
    }).collect();
    for pass in [true, false] {
        for (e, good) in &ends {
            if *good != pass || cheb(*e, src) < (far / 2).max(3) { continue; }
            let away = cheb(*e, hostile);
            if pass && away > here { return Some(*e); }
            if best.is_none_or(|b| away > b.1) { best = Some((*e, away)); }
        }
    }
    best.filter(|b| b.1 > here).map(|b| b.0)
}

impl EventCtl {
    /// `f` is our own flee walk timing out short of its tile (a wall, a river): the danger is behind us, so it is not a
    /// failure to count toward a relog or report as "reach" (Kit Weaver, Lumbridge thieves, 2026-11-21)
    /// seconds since our last flee walk was ordered, and its target (death instrumentation)
    /// the npc our running action works (Exec::npc_target), kept ENGAGED_FOR after the action ends
    /// a talk order was cancelled (a trade window opened): answer the call again
    pub fn untalk(&mut self) { self.talked.clear(); }
    pub fn note_target(&mut self, nid: Option<u16>) { if let Some(n) = nid { self.engaged = Some((n, Instant::now())); } }
    fn engaged_with(&self, nid: u16) -> bool { !self.poison_care && self.engaged.is_some_and(|(n, t)| n == nid && t.elapsed() < ENGAGED_FOR) }
    pub fn flee_note(&self) -> String { self.flee_to.map(|(x, z, t)| format!("{}s ago to {x},{z}", t.elapsed().as_secs())).unwrap_or_else(|| "none".into()) }
    pub fn flee_ended_short(&self, f: &crate::exec::Fail) -> bool {
        matches!((&f.action, self.flee_to), (Some(Action::WalkNear(x, z, _)), Some((tx, tz, t))) if *x == tx && *z == tz && t.elapsed() < Duration::from_secs(90))
    }
    /// Leftovers from random events, one packet per 1.2 s, only outside trades and dialogues:
    /// rub the genie lamp (into Prayer, for every bot), put a lost pickaxe head back on its
    /// handle, drop junk rewards. Returns 0 = nothing, 1 = sent, 2 = sent and the bot must stand still (walking would
    /// close the lamp window or cancel the pickup).
    /// `keep`: objs the bot needs right now (a questing Steel's quest items: Vampire Slayer's beer is on JUNK, Wyn Steel bought
    /// one and dropped it the next frame, in a loop, 2026-11-18)
    pub fn housekeeping(&mut self, w: &World, out: &mut crate::net::Out, _crafter: bool, trading: bool, keep: &[u16]) -> u8 {
        if trading || w.chat.is_some() || self.house_last.is_some_and(|t| t.elapsed() < Duration::from_millis(1200)) { return 0; }
        let done = |s: &mut Self| { s.house_last = Some(Instant::now()); 2 };
        // genie lamp: the xplamp interface is open → pick the skill, then confirm
        if w.main_if == Some(IF_XPLAMP) {
            out.if_button(XPLAMP_PRAYER); out.if_button(XPLAMP_CONFIRM);
            self.log.push("genie lamp: xp into Prayer".into());
            return done(self);
        }
        if w.main_if.is_some() { return 0; }
        if let Some(slot) = w.inv.first_slot(OBJ_GENIE_LAMP) { out.op_held1(OBJ_GENIE_LAMP, slot); return done(self); }
        // lost pickaxe head: handle off the hand, head off the floor, then use one on the other
        let handle_worn = w.worn.slots.get(WEARPOS_RHAND).copied().flatten().is_some_and(|(o, _)| o == OBJ_PICKAXE_HANDLE);
        let handle_slot = w.inv.first_slot(OBJ_PICKAXE_HANDLE);
        if !handle_worn && handle_slot.is_none() { self.pickaxe_since = None; }
        let given_up = self.pickaxe_since.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(30) && (handle_worn || handle_slot.is_some());
        if given_up && PICKAXE_HEADS.iter().all(|h| !w.has(*h)) {
            if let Some(hs) = handle_slot { out.drop_slot(OBJ_PICKAXE_HANDLE, hs); self.log.push("lost pickaxe: head out of reach for 30 s; dropping the handle".into()); self.house_last = Some(Instant::now()); return 1; }
        }
        if handle_worn || handle_slot.is_some() {
            let head = PICKAXE_HEADS.iter().find_map(|h| w.inv.first_slot(*h).map(|s| (*h, s)));
            match (handle_slot, head) {
                (Some(hs), Some((h, s))) => { out.op_held_u(h, s, OBJ_PICKAXE_HANDLE, hs); self.log.push("lost pickaxe: head reattached".into()); return done(self); }
                (None, _) if handle_worn && w.free_slots() > 0 => { out.inv_button(1, OBJ_PICKAXE_HANDLE, WEARPOS_RHAND, crate::ids::COM_WORN); return done(self); }
                (_, None) => if let Some((x, z, o, _)) = w.nearest_obj(&PICKAXE_HEADS) {
                    if w.dist(x, z) <= 12 && w.free_slots() > 0 && !given_up { self.log.push(format!("lost pickaxe: taking head {o} at {x},{z} from {:?} (dist {})", w.pos(), w.dist(x, z))); out.take_obj_walk(x, z, o, true); return done(self); }
                },
                _ => {}
            }
        }
        if let Some((o, slot)) = junk_to_drop(w, keep) { out.drop_slot(o, slot); self.house_last = Some(Instant::now()); return 1; }
        0
    }

    /// Called every think tick. Returns a plan that must pre-empt whatever the bot is doing.
    pub fn interrupt(&mut self, name: &str, w: &mut World, trading: bool, busy: bool, owners: &std::collections::HashMap<u16, String>, plant_turn: &[u16]) -> Option<Vec<Action>> {
        let others = |nid: u16| owners.get(&nid).is_some_and(|o| o != name); // the fleet knows it's someone else's event
        let region = w.region();
        let me = name.to_lowercase();
        let said: Vec<(u16, u16, String)> = w.npc_said.drain(..).collect();
        self.talked.retain(|(_, t)| t.elapsed() < Duration::from_secs(30));
        self.called.retain(|(_, _, t)| t.elapsed() < Duration::from_secs(60));
        for (nid, ntype, text) in &said {
            if [NPC_OLD_MAN, NPC_GENIE, NPC_DWARF].contains(ntype) && text.to_lowercase().contains(&me) && !others(*nid) && !self.called.iter().any(|(n, _, _)| n == nid) { self.called.push((*nid, *ntype, Instant::now())); }
        }
        if region != Region::Maze { self.in_maze = false; }
        // strange plant (triffid event): pick its fruit; that ends the event before it turns hostile
        for m in w.messages.iter() {
            if m.contains("not here for you") {
                if let Some((nid, _)) = self.plant_try.take() {
                    self.not_mine.push(nid);
                    if !self.plant_not_ours.iter().any(|(n, _)| *n == nid) { self.plant_not_ours.push((nid, Instant::now())); }
                    self.log.push(format!("triffid event: strange plant #{nid} is someone else's; leaving it"));
                }
            }
            if m.contains("isn't ready to be picked") {
                if let Some((nid, _)) = self.plant_try { self.claims.push((nid, "fruit not ripe")); /* only its target is told this: the owner is known fleet-wide, so the crafter never spends a trade on it (2026-12-11) */ if self.plant_wait.is_none_or(|(n, _)| n != nid) { self.plant_wait = Some((nid, Instant::now())); self.log.push(format!("triffid event: strange plant #{nid} not ripe yet; staying beside it")); } }
            }
            if m.contains("not here for you") || m.contains("You pick the fruit") { self.plant_wait = None; }
            if m.contains("You pick the fruit") { self.log.push("triffid event: picked the fruit".into()); if let Some((nid, _)) = self.plant_try { self.claims.push((nid, "picked")); if !self.plant_not_ours.iter().any(|(n, _)| *n == nid) { self.plant_not_ours.push((nid, Instant::now())); } } self.plant_try = None; } // a picked plant is done: never pick it again (Flint re-picked #10405 every 4 s for 8 min, 2026-11-23)
        }
        self.plant_not_ours.retain(|(_, t)| t.elapsed() < Duration::from_secs(300));
        // instrument (Siv Tanner died poisoned beside plant #9714 that turned hostile 56 s after it sprang, never picked, 2026-11-22):
        // a plant within 2 tiles that isn't our turn: why
        if let Some(n) = w.npcs.list.iter().find(|n| n.ntype == NPC_PLANT && w.dist(n.x, n.z) <= 2) {
            if !plant_turn.contains(&n.nid) && self.plant_skip_logged != Some(n.nid) {
                self.plant_skip_logged = Some(n.nid);
                self.log.push(format!("triffid event: strange plant #{} within 2 but not our turn (trading {trading}, busy {busy}, owner {:?}, not_ours {}, in my not_mine {})", n.nid, owners.get(&n.nid), self.plant_not_ours.iter().any(|(p, _)| *p == n.nid), self.not_mine.contains(&n.nid)));
            }
        }
        if !trading {
            let defer = self.defer_plants;
            let plant = w.npcs.list.iter().filter(|n| n.ntype == NPC_PLANT && !(defer && crate::army::plant_beside(w, n.x, n.z)) && !self.plant_not_ours.iter().any(|(p, _)| *p == n.nid) && !others(n.nid) && plant_turn.contains(&n.nid) && w.dist(n.x, n.z) <= 2).min_by_key(|n| w.dist(n.x, n.z)).map(|n| n.nid);
            if let Some(nid) = plant {
                if self.plant_try.is_none_or(|(_, t)| t.elapsed() > Duration::from_secs(if self.plant_wait.is_some() { 2 } else { 4 })) {
                    if self.plant_try.is_none_or(|(n, _)| n != nid) { let pp = w.npcs.list.iter().find(|n| n.nid == nid).map(|n| (n.x, n.z, n.face)); self.log.push(format!("triffid event: strange plant #{nid} next to us; picking (me {:?}, plant {:?}, busy {busy}, hurt {})", w.pos(), pp, w.hurt_recently(10))); }
                    self.plant_try = Some((nid, Instant::now()));
                    self.trying.push(nid);
                    return Some(vec![Action::OpNpcId { op: 1, nid, until: Cond::Any(vec![Cond::Has(OBJ_TRIFFID_FRUIT), Cond::Msg("not here for you"), Cond::Msg("isn't ready"), Cond::Msg("You pick the fruit")]), timeout: 6 }]);
                }
            }
        }
        // our plant isn't ripe yet: wait beside it (a bot that wandered off let it turn angry and bite its owner, 213 of 217 poisonings in 3 days, 2026-11-25)
        if let Some((nid, since)) = self.plant_wait {
            let p = w.npcs.list.iter().find(|n| n.nid == nid && n.ntype == NPC_PLANT).map(|n| (n.x, n.z));
            if since.elapsed() > Duration::from_secs(70) || p.is_none() { self.plant_wait = None; }
            else if let (Some((px, pz)), false) = (p, trading) {
                return Some(vec![if w.dist(px, pz) > 1 { Action::WalkNear(px, pz, 1) } else { Action::Wait { until: Cond::Has(OBJ_TRIFFID_FRUIT), timeout: 1 } }]);
            }
        }
        // something attacking us, or poisoned in the altar: leave, even mid-trade (a death drops everything we hold)
        // only when it is after *us* (face-entity = our slot): a random-event npc targets one player, and at a busy bank
        // "anything within 3 tiles" scattered ~60 bots for one triffid. No target known yet: only when adjacent.
        let mine = w.pid.map(|p| p + 32768);
        let hostile = w.npcs.list.iter().find(|n| ((NPC_TRIFFIDS.contains(&n.ntype) && n.ntype != NPC_PLANT) || n.ntype == NPC_SWARM || NPC_GOLEMS.contains(&n.ntype) || is_guardian(n.ntype)
            // the angry drunken dwarf (opplayer2 mode, face ffff in our view) hit Fen Cooper 10 to 0 at fish_rimmington, "hurt, no flee", 2026-11-24: a hostile one only once it hurts us
            || (n.ntype == NPC_DWARF && w.hurt_recently(10)))
            && w.dist(n.x, n.z) <= if is_guardian(n.ntype) || n.ntype == NPC_ANGRY_TRIFFID { 8 } else { 3 } && !others(n.nid) && (Some(n.face) == mine || owners.get(&n.nid).is_some_and(|o| o == name) || (n.face == 0xffff && w.dist(n.x, n.z) <= 1 && w.hurt_recently(10)))).map(|n| (n.x, n.z, n.ntype));
        // any other npc hitting a gatherer (a nasty tree a site filter missed killed Max Miller at Draynor Manor still
        // chopping, "last flee none", 2026-11-21): hurt within ATTACK_SECS by an npc within 2 tiles that faces our slot,
        // not the npc we work ourselves (a pickpocket mark's stun)
        let attacker = if hostile.is_none() && self.flee_attackers && w.hurt_recently(ATTACK_SECS) {
            w.npcs.list.iter().filter(|n| Some(n.face) == mine && w.dist(n.x, n.z) <= attack_reach(n.ntype) && !self.engaged_with(n.nid)).min_by_key(|n| w.dist(n.x, n.z)).map(|n| (n.x, n.z, n.ntype))
        } else { None };
        // widened second match (a wolf facing us at distance 4 was missed, "hurt, no flee", 2026-11-22): only when the tight one found
        // nothing, hurt within 3 s, reach + 2, and not a poison tick (poison's hits face no npc)
        let attacker = attacker.or_else(|| {
            if hostile.is_some() || !self.flee_attackers || !w.hurt_recently(3) || w.poison_sev() > 0 { return None; }
            w.npcs.list.iter().filter(|n| Some(n.face) == mine && w.dist(n.x, n.z) <= attack_reach(n.ntype) + 2 && !self.engaged_with(n.nid)).min_by_key(|n| w.dist(n.x, n.z)).map(|n| (n.x, n.z, n.ntype))
        });
        let hostile = hostile.or(attacker);
        // the teleport is the flee (66 Miners fled the mugger 20 tiles from Aubury's door and walked back, 2026-11-25): a Miner hit by the mugger
        // within reach of Aubury, hp >= 4, the mugger not between us and him, keeps the plan's teleport op (or its walk to the bank); a hit
        // still coming 12 s on (the op failed) falls back to the walk flee
        let mut tp_skip = false;
        if let (true, Some((ax, az, NPC_MUGGER)), Some((x, z, 0))) = (self.mugger_teleport, attacker, w.pos()) {
            let aub = w.npcs.list.iter().find(|n| n.ntype == crate::ids::NPC_AUBURY).map(|n| (n.x as i32, n.z as i32)).unwrap_or((3253, 3402));
            let d = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs().max((a.1 - b.1).abs());
            let (me, mug) = ((x as i32, z as i32), (ax as i32, az as i32));
            let between = d(mug, aub) < d(me, aub) && d(mug, me) < d(me, aub);
            if d(me, aub) <= 8 && w.level(3) >= 4 && !between && w.region() == Region::Surface
                && self.mugger_tp_since.is_none_or(|t| t.elapsed() < Duration::from_secs(12)) {
                if self.mugger_tp_since.is_none() { self.mugger_tp_since = Some(Instant::now()); self.log.push(format!("mugger hit at {x},{z} (hp {}): the Aubury teleport is the flee", w.level(3))); }
                tp_skip = true;
            }
        } else if !w.hurt_recently(20) { self.mugger_tp_since = None; }
        let hostile = if tp_skip { None } else { hostile };
        // instrument (Digger deaths at mine_exam_centre 2026-11-22: hp 10 to 0 in under a minute, no flee, no npc seen): every hp
        // drop of a gatherer that did not trigger a flee, with each npc within 4 tiles (type, dist, face vs our slot) and the poison
        if hostile.is_none() && !tp_skip && self.flee_attackers && w.hurt_recently(2) && self.hurt_logged.is_none_or(|t| t.elapsed() > Duration::from_secs(4)) {
            self.hurt_logged = Some(Instant::now());
            let near: Vec<String> = w.npcs.list.iter().filter(|n| w.dist(n.x, n.z) <= 4).take(6).map(|n| format!("{}#{}@{} face {:x}", n.ntype, n.nid, w.dist(n.x, n.z), n.face)).collect();
            self.log.push(format!("hurt, no flee: hp {:?} at {:?} slot {:?} poison {} npcs [{}]", w.stats.get(&3), w.pos(), mine, w.poison_sev(), near.join(", ")));
        }
        // instrument (Digger deaths to rock golems that no flee line preceded, Pip Smith / Juno Turner / Jo Miller 2026-11-22): every 3 s
        // while a golem / swarm / guardian is within 8 tiles, why `hostile` is or isn't set: its face vs our slot, the fleet's owner, hp, busy
        if self.flee_attackers && self.ev_near_logged.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            let near: Vec<String> = w.npcs.list.iter().filter(|n| (NPC_GOLEMS.contains(&n.ntype) || n.ntype == NPC_SWARM || is_guardian(n.ntype)) && w.dist(n.x, n.z) <= 8)
                .take(4).map(|n| format!("{}#{}@{} face {:x} owner {:?}", n.ntype, n.nid, w.dist(n.x, n.z), n.face, owners.get(&n.nid))).collect();
            if !near.is_empty() {
                self.ev_near_logged = Some(Instant::now());
                self.log.push(format!("event npc near: hostile {:?} hp {:?} at {:?} slot {:?} busy {busy} trading {trading} fled {:?}s [{}]", hostile, w.stats.get(&3), w.pos(), mine, self.fled.map(|t| t.elapsed().as_secs()), near.join(", ")));
            }
        }
        // exploding rock (macro_event_gas.rs2: a mining swing may turn the rock into macro_<ore>rock1/2 (loc 2119..=2138), the server keeps
        // swinging for us and the 5th swing deals 10 damage + breaks the pickaxe): Digger deaths at mine_exam_centre 2026-11-22, hp 10 to 0
        // with no npc and no flee line. A walk ends the swing; hp over 10 survives it.
        if self.flee_attackers && hostile.is_none() && w.level(3) <= 10 && self.fled.is_none_or(|t| t.elapsed() > Duration::from_secs(8)) {
            if let Some((x, z, _)) = w.pos() {
                let gas = w.locs.iter().find(|((lx, lz), v)| (lx - x as i32).abs().max((lz - z as i32).abs()) <= 3 && v.iter().any(|(_, id)| GAS_LOCS.contains(id))).map(|((lx, lz), _)| (*lx, *lz));
                if let Some((gx, gz)) = gas {
                    self.fled = Some(Instant::now());
                    let (dx, dz) = ((x as i32 - gx).signum(), (z as i32 - gz).signum());
                    let (dx, dz) = if (dx, dz) == (0, 0) { (1, 0) } else { (dx, dz) };
                    let me = (x as i32, z as i32);
                    // the straight line may end at a wall (Tove Tanner at the Falador coal mine, 3047,9737: 6 tiles off timed out, looped 2026-11-25):
                    // a tile the server's move click reaches, away from the rock, else a 2-tile step
                    const RING: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
                    let base = RING.iter().position(|d| *d == (dx, dz)).unwrap_or(0);
                    let cands: Vec<(i32, i32)> = [0usize, 1, 7, 2, 6, 3, 5, 4].iter().map(|o| RING[(base + o) % 8]).collect();
                    let found = crate::webwalk::graph().map(|g| &g.map).and_then(|m| flee_tile(m, w.pos().map(|p| p.2).unwrap_or(0), me, &cands, 6, (gx, gz), |_| true, |_| true));
                    let to = found.unwrap_or((me.0 + dx * 2, me.1 + dz * 2));
                    self.flee_to = Some((to.0, to.1, Instant::now()));
                    self.log.push(format!("gas rock at {gx},{gz}: stepping off from {x},{z} to {},{} (reachable {}, hp {:?})", to.0, to.1, found.is_some(), w.stats.get(&3)));
                    return Some(vec![Action::WalkNear(to.0, to.1, 3)]);
                }
            }
        }
        if hostile.is_some() || (crate::site::of_region(region).is_some() && w.in_danger() && crate::army::runes_held(w) >= 1000) {
            // a flee that left us still being hit (Finn Fletch, tree spirit 438: first flee stalled, 8 s of hits, hp 8 to 3, died 2026-11-23)
            // is retried after 3 s, rotating the direction (tries); the spirit's leash is 5 tiles from its spawn
            let wait = if hostile.is_some() && w.hurt_recently(2) { 3 } else { 8 };
            if self.fled.is_none_or(|t| t.elapsed() > Duration::from_secs(wait)) {
                self.fled = Some(Instant::now());
                match attacker {
                    Some((ax, az, t)) => { self.log.push(format!("flee (attacked by npc {t} at {ax},{az}, hp {:?})", w.stats.get(&3))); self.fled_from = Some((t, ax, az)); }
                    None => self.log.push(format!("danger ({}); leaving", hostile.map(|h| format!("npc {} at {},{}", h.2, h.0, h.1)).unwrap_or_else(|| "poisoned".into()))),
                }
                match region {
                    r if crate::site::of_region(r).is_some() => return Some(vec![crate::site::exit_altar(w)]),
                    Region::Mine => { let p = crate::army::nearest_portal(w); return Some(vec![Action::OpLoc { op: 1, id: p.0, x: p.1, z: p.2, until: Cond::NotRegion(Region::Mine), timeout: 40, resend: 4 }]); }
                    _ => if let (Some((hx, hz, _)), Some((x, z, _))) = (hostile, w.pos()) {
                        // one origin per episode (an npc that circles us flipped the direction every 8 s: Mae Carter
                        // oscillated beside a triffid and died, 2026-11-21); a retry rotates the direction (walls)
                        let (ox, oz, tries) = match self.flee_ep {
                            // (an attacker is a different npc than the episode's: Tove Tanner fled a triffid seed, was bitten by a rat south of him, and
                            // kept the triffid's origin, so the second flee ran toward the rat and he died, 2026-11-22)
                            Some((ox, oz, t, n)) if attacker.is_none() && t.elapsed() < Duration::from_secs(40) => (ox, oz, n + 1),
                            _ => (hx as i32, hz as i32, 0),
                        };
                        self.flee_ep = Some((ox, oz, Instant::now(), tries));
                        const RING: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
                        let (dx, dz) = ((x as i32 - ox).signum(), (z as i32 - oz).signum());
                        let base = RING.iter().position(|d| *d == (dx, dz)).unwrap_or(0);
                        // not into a known hostile spawn's reach: a swarm event at the Taverley trees sent Lena Reeve and Hal Fisher
                        // 10 tiles north into the white wolves (2870,3438), which chased and killed them (2026-11-22)
                        let order = [0usize, 2, 6, 4, 1, 7, 3, 5];
                        let cands: Vec<(i32, i32)> = (0..8).map(|i| (tries + i) % 8).map(|i| RING[(base + order[i]) % 8]).collect();
                        let pick = cands.iter().copied()
                            .find(|(rx, rz)| [5, 10].iter().all(|k| crate::nav::spawns_near((x as i32 + rx * k, z as i32 + rz * k), 4) == 0) && flee_away(*rx, *rz, (hx as i32 - x as i32, hz as i32 - z as i32)))
                            .unwrap_or(RING[(base + order[tries % 8]) % 8]);
                        // a skill guardian (river troll, tree spirit, zombie) chases past 10 tiles and killed a 10-hp fisher that fled 10 (Bram Thatch, 2026-11-24): 20
                        let far = if is_guardian(hostile.map(|h| h.2).unwrap_or(0)) || hostile.is_some_and(|h| h.2 == NPC_ANGRY_TRIFFID) || hostile.is_some_and(|h| h.2 == NPC_DWARF || h.2 == NPC_MUGGER) { 20 } else { 10 };
                        // the ring tile may be sea or a wall (Edda Thatch fled 4 times to 2977,3153 and never moved, 2026-11-24): walkable, reachable tiles only
                        let me = (x as i32, z as i32);
                        let walk = crate::webwalk::graph().map(|g| &g.map);
                        let safe = |d: &(i32, i32)| [5, 10].iter().all(|k| crate::nav::spawns_near((me.0 + d.0 * k, me.1 + d.1 * k), 4) == 0) && flee_away(d.0, d.1, (hx as i32 - me.0, hz as i32 - me.1));
                        // a flee must not end somewhere worse: on the ground, an end tile is "good" only if the bot can leave it again (nav::leavable)
                        let ground = w.pos().is_some_and(|p| p.2 == 0);
                        let found = walk.and_then(|m| flee_tile(m, w.pos().map(|p| p.2).unwrap_or(0), me, &cands, far, (hx as i32, hz as i32), safe, |e| !ground || crate::nav::leavable(m, e)));
                        // no tile the server's move click can reach is farther from the hostile (a fenced pen: Ned Steel stood at 3231,3295 against the
                        // pen's south fence, 14 clicks toward 3231,3275 went nowhere, a zombie killed him, 2026-11-24): webwalk out, through the pen's door
                        if found.is_none() && walk.is_some() && w.pos().is_some_and(|p| p.2 == 0) {
                            let g = (me.0 + pick.0 * 20, me.1 + pick.1 * 20);
                            self.flee_to = None;
                            self.log.push(format!("flee: from {x},{z} boxed in, travel to near {},{} (origin {ox},{oz}, try {tries}, hp {:?})", g.0, g.1, w.stats.get(&3)));
                            return Some(vec![Action::Travel(crate::webwalk::render::Goal::near(0, g.0, g.1, 6))]);
                        }
                        let to = found.unwrap_or((me.0 + pick.0 * far, me.1 + pick.1 * far));
                        // upstairs (the Cutler's knife room, 3218,3418 level 1: a 5-tile room, the flags above ground are not the server's, Lux Carter died there
                        // fleeing 8 times to 3219,3413 and walking back between, 2026-11-24): leave by the stairs, to the street 20 tiles off, with webwalk
                        if w.pos().is_some_and(|p| p.2 >= 1) {
                            let g = (me.0 + pick.0 * 20, me.1 + pick.1 * 20);
                            self.flee_to = None;
                            self.log.push(format!("flee: from {x},{z} level {} downstairs to near {},{} (origin {ox},{oz}, try {tries}, hp {:?})", w.pos().map(|p| p.2).unwrap_or(1), g.0, g.1, w.stats.get(&3)));
                            return Some(vec![Action::Travel(crate::webwalk::render::Goal::near(0, g.0, g.1, 6))]);
                        }
                        // the mugger flee (Varrock, 3254,3398 to 3290,3385): move_click's simulated end is past a fence the walk cannot cross, 13+8 Miners timed
                        // out short at 3287,3412 (2026-11-28): webwalk goes round through the doors
                        if hostile.is_some_and(|h| h.2 == NPC_MUGGER) && walk.is_some() {
                            self.flee_to = None;
                            self.log.push(format!("flee: from {x},{z} travel to near {},{} (mugger; origin {ox},{oz}, try {tries}, hp {:?})", to.0, to.1, w.stats.get(&3)));
                            return Some(vec![Action::Travel(crate::webwalk::render::Goal::near(0, to.0, to.1, 6))]);
                        }
                        self.flee_to = Some((to.0, to.1, Instant::now()));
                        // instrument (triffid deaths 2026-11-21: Fen Dyer / Nia Miller stayed on their tile after 'leaving'): where from/to, try, hp
                        self.log.push(format!("flee: from {x},{z} to {},{} (origin {ox},{oz}, try {tries}, hp {:?}, poison due {})", to.0, to.1, w.stats.get(&3), w.poison_left()));
                        return Some(vec![Action::WalkNear(to.0, to.1, 3)]);
                    },
                }
            }
        }
        // a call from our own event npc is answered even mid-trade (the caller closes the trade window)
        if trading && !self.called.iter().any(|(n, _, _)| !self.talked.iter().any(|(t, _)| t == n)) { return None; }

        // poisoned within reach of death (poison takes hp to 0: Siv Tanner, 10 hp, died 97 s after a triffid's poison with
        // no npc near, 2026-11-22): cure or eat what we hold, else stand still out of the way until it has run out. The
        // gather loop walking back to work is what met the next hit. (A cure closes a fletch batch: dying costs more.)
        if self.poison_care && crate::quest::survive::poison_peril(w) {
            let (hp, left) = (w.level(3), w.poison_left());
            if let Some(o) = crate::quest::survive::poison_cure(w) {
                if self.poison_ate.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
                    self.poison_ate = Some(Instant::now());
                    self.log.push(format!("poisoned at hp {hp}, ~{left} poison due (severity {}): consuming {o}", w.poison_sev()));
                    return Some(vec![Action::OpHeld { obj: o, until: Cond::Any(vec![Cond::Msg("You eat"), Cond::Msg("You drink")]), timeout: 4 }]);
                }
            } else if let Some((plan, why)) = crate::quest::survive::poison_lethal_plan(w) {
                // resting is death when more poison is due than hp: shed all but the tools (or fetch known bank food); debounced, and
                // never replaced by a rest while it runs (Jasper hp 9, due 15 rested 1 tick after the decision and died, 2026-11-24)
                if self.poison_bank.is_none_or(|t| t.elapsed() > Duration::from_secs(45)) {
                    self.poison_bank = Some(Instant::now());
                    self.log.push(if why.starts_with("lethal poison") { why } else { format!("poisoned at hp {hp}, ~{left} poison due, no cure or food held: {why}") });
                    return Some(plan);
                }
            } else if !crate::quest::survive::FOOD.iter().any(|(f, _)| w.has(*f)) && self.poison_rest.is_none_or(|(t, secs)| t.elapsed().as_secs() > secs) {
                // (as long as this poison lasts: 3 min for a triffid's, 16 for a tribesman's; poison_secs_left)
                let secs = w.poison_secs_left() + 20;
                self.poison_rest = Some((Instant::now(), secs));
                self.log.push(format!("poisoned at hp {hp}, ~{left} poison due (severity {}), no cure or food held: resting {secs} s until it runs out", w.poison_sev()));
                return Some(vec![Action::Wait { until: Cond::PoisonOver, timeout: secs }]);
            }
        }

        // someone is calling our name
        let calls: Vec<(u16, u16)> = self.called.iter().map(|(n, t, _)| (*n, *t)).collect();
        for (nid, ntype) in &calls {
            if others(*nid) || self.talked.iter().any(|(n, _)| n == nid) { continue; }
            // inside the maze the Old Man has said his piece: talking to him again broke Runelord's maze walk 29 s in
            // ("npc 410 called us" → FAIL op1 npc → re-plan, 2026-11-25); the only way out is the centre
            if region == Region::Maze { continue; }
            // the crafter's trade first (a call or an op closes it): the caller waits, and the free ticks between cycles answer it
            if self.trade_hot && self.called.iter().any(|(n, _, t)| n == nid && t.elapsed() < Duration::from_secs(20)) { continue; }
            self.talked.push((*nid, Instant::now()));
            self.claims.push((*nid, "called us"));
            self.log.push(format!("random event: npc {ntype} called us; talking to it (trading {trading})"));
            return Some(vec![
                // the caller may be gone before we reach it (event ended, box given, another bot answered): that is done, not a FAIL (157 bots, 2026-11-30)
                Action::OpNpcId { op: 1, nid: *nid, until: Cond::Any(vec![Cond::ChatOpen, Cond::NpcIdGone(*nid)]), timeout: 15 },
                Action::Dialog { choices: vec![], until: Cond::All(vec![]), timeout: 20 },
            ]);
        }
        // hostile event npc right next to us in the mine: walk out through the portal (golems die with the event)
        if region == Region::Mine {
            let golem_said = said.iter().any(|(_, t, x)| NPC_GOLEMS.contains(t) && x.contains("flee"));
            let close = w.npcs.list.iter().any(|n| (NPC_GOLEMS.contains(&n.ntype) || n.ntype == NPC_SWARM) && w.dist(n.x, n.z) <= 2);
            if golem_said && close {
                self.log.push("random event: rock golem; fleeing through the portal".into());
                let p = crate::army::nearest_portal(w);
                return Some(vec![Action::OpLoc { op: 1, id: p.0, x: p.1, z: p.2, until: Cond::NotRegion(Region::Mine), timeout: 40, resend: 4 }]);
            }
        }
        // the maze: solve it (pre-empt the action that was running when we were teleported), from the room we stand in.
        // A re-plan mid-maze (a hot reload drops every plan; a leg timed out) took the start nearest to us, and an exact
        // route resumes only from a waypoint we stand on: 10 bots walked at a first waypoint behind one-way doors for
        // 30+ min (2026-11-17). So: walk to our room's waypoint ("_maze"), and the route resumes on it.
        if region == Region::Maze && (!self.in_maze || !busy) {
            self.in_maze = true;
            let pos = w.pos().map(|(x, z, _)| (x, z)).unwrap_or((0, 0));
            let (walk, how) = match maze_resume(pos.0, pos.1) {
                Some((route, x, z)) => (vec![Action::WalkTo(x, z), Action::Route(route.into())], format!("{route} from {x},{z}")),
                // no "_maze" table: the start nearest to us
                None => { let n = (0..4).min_by_key(|i| (MAZE_STARTS[*i].0 - pos.0).abs() + (MAZE_STARTS[*i].1 - pos.1).abs()).unwrap(); (vec![Action::Route(format!("maze_{n}"))], format!("start {n}")) }
            };
            self.log.push(format!("random event: maze at {},{} ({how}); solving", pos.0, pos.1));
            return Some([
                vec![Action::Dialog { choices: vec![], until: Cond::All(vec![]), timeout: 10 }], // the Old Man's instructions
                walk,
                vec![Action::OpLoc { op: 1, id: LOC_MAZE_SHRINE.0, x: LOC_MAZE_SHRINE.1, z: LOC_MAZE_SHRINE.2, until: Cond::NotRegion(Region::Maze), timeout: 30, resend: 5 }],
            ].concat());
        }
        None
    }

    /// Ground loot: any bot that sees air runes (a dead crafter's pile, revealed to everyone after 60 s) or coins within
    /// 15 tiles walks over and takes them. Returns true while pursuing (the caller skips planning). The stack is
    /// banked at the bot's next bank visit.
    pub fn loot_tick(&mut self, w: &World, out: &mut crate::net::Out, coins: bool) -> bool {
        // the crafter drops coins (he needs 27 slots for essence): if he looted them too, he'd loop drop → take forever;
        // and ferries grabbing that pile between the two trade screens walked out of every trade (11 h outage, 2026-11-15)
        let wanted: &[u16] = if coins { &[crate::ids::AIR_RUNE, crate::ids::BODY_RUNE, crate::ids::COINS] } else { &[crate::ids::AIR_RUNE, crate::ids::BODY_RUNE] };
        // worth a detour only in bulk (4 miners chased a single dropped rune): 100+ runes or 25+ coins
        let Some((x, z, obj, n)) = w.nearest_obj(wanted).filter(|(x, z, o, n)| w.dist(*x, *z) <= 15 && *n >= if crate::site::RUNES.contains(o) { 100 } else { 25 })
            else { self.loot_target = None; return false };
        if w.free_slots() == 0 && !w.has(obj) { return false; } // nowhere to put it (a stackable we already hold always fits)
        if self.loot_target != Some((x, z, obj)) { self.loot_target = Some((x, z, obj)); self.log.push(format!("loot: {n} x obj {obj} at {x},{z}; taking it")); self.loot_last = None; }
        if self.loot_last.is_none_or(|t| t.elapsed() > Duration::from_millis(1800)) {
            if w.main_if.is_some() { out.close_modal(); }
            out.move_click(x, z, true);
            out.take_obj(x, z, obj);
            self.loot_last = Some(Instant::now());
        }
        true
    }

    /// Strange box: open it and answer, one box at a time. Returns true while we hold one (the caller then skips
    /// planning: the box can't be dropped, and it replicates while we ignore it).
    pub fn call_pending(&self) -> bool { self.called.iter().any(|(n, _, _)| !self.talked.iter().any(|(t, _)| t == n)) }

    pub fn cube_tick(&mut self, w: &World, out: &mut crate::net::Out) -> bool {
        if !w.has(OBJ_STRANGE_BOX) { self.cube_since = None; return false; }
        if self.cube_last.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) { return true; }
        if w.main_if == Some(IF_CUBE) {
            match cube_answer(w) {
                Some(i) => { out.if_button(COM_CUBE_ANSWER_BUTTON1 + i as u16); self.log.push(format!("random event: strange box; answering {i}")); }
                None => { self.log.push(format!("random event: strange box; can't read question {:?}", w.texts.get(&COM_CUBE_QUESTION))); out.close_modal(); }
            }
        } else if w.chat.is_some() { out.resume(); }
        else if w.main_if.is_none() { if let Some(slot) = w.inv.first_slot(OBJ_STRANGE_BOX) { out.op_held1(OBJ_STRANGE_BOX, slot); } }
        else { out.close_modal(); }
        // diagnostic (Flint's box stall, 2026-11-30): every ~15 s while we hold a box, say what the handler sees
        let since = *self.cube_since.get_or_insert_with(Instant::now);
        if self.cube_diag.is_none_or(|t| t.elapsed() > Duration::from_secs(15)) {
            self.cube_diag = Some(Instant::now());
            self.log.push(format!("random event: strange box held {} s: main_if {:?} chat {:?} in_trade {} q {:?}", since.elapsed().as_secs(), w.main_if, w.chat, crate::army::in_trade(w), w.texts.get(&COM_CUBE_QUESTION)));
        }
        self.cube_last = Some(Instant::now());
        true
    }

    /// Mime stage: watch the mime, then click the same emote when the emote chat opens. Returns true while on stage
    /// (the caller then skips its own planning).
    pub fn mime_tick(&mut self, w: &World, out: &mut crate::net::Out) -> bool {
        if w.region() != Region::MimeStage { self.mime_emote = None; return false; }
        if let Some(m) = w.npcs.list.iter().find(|n| n.ntype == NPC_MIME) {
            if m.anim_n != self.mime_anim_n {
                self.mime_anim_n = m.anim_n;
                if let Some(i) = MIME_ANIMS.iter().position(|a| *a == m.anim) { self.mime_emote = Some(i); }
            }
        }
        if w.chat == Some(IF_MIME_EMOTES) {
            if let Some(i) = self.mime_emote {
                if self.mime_last_click.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
                    out.if_button(COM_MIME_FIRST + i as u16);
                    self.log.push(format!("random event: mime did emote {i}; copying"));
                    self.mime_last_click = Some(Instant::now());
                    self.mime_emote = None;
                }
            }
        } else if w.chat.is_some() && self.mime_last_click.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            out.resume(); // the Old Man's "copy the mime's performance" box
            self.mime_last_click = Some(Instant::now());
        }
        true
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn axe_parts_drop_only_with_a_working_axe() {
        let mut w = crate::world::World::default();
        w.inv.slots = vec![Some((494, 1)), Some((510, 1)), Some((3057, 1))];
        assert_eq!(super::junk_to_drop(&w, &[]), Some((3057, 2)), "mime costume goes, broken axe parts stay without an axe");
        w.inv.slots.push(Some((crate::fleet::AXE, 1)));
        assert_eq!(super::junk_to_drop(&w, &[3057]), Some((494, 0)));
    }
    #[test]
    fn guardians_come_from_content() {
        use super::is_guardian;
        // watchman 431-436, zombie 419-424, shade 425-430, golem 413-418, river troll 391-396, tree spirit 438-443
        for r in [431..=436u16, 419..=424, 425..=430, 413..=418, 391..=396, 438..=443] { for t in r { assert!(is_guardian(t), "{t}"); } }
        // ents 444-452, whirlpools 403-406, bigfish, geni, mage, swarm, triffids, dwarf
        for t in (444..=452u16).chain(403..=406).chain([390, 409, 410, 411, 407, 408, 956]) { assert!(!is_guardian(t), "{t}"); }
    }

    #[test]
    fn flee_target_is_replaced_off_the_sea() {
        // coast at 2997,3173: the sea is x < 2990 (west) and z < 3165 (south); the ring tile (-1,-1) * 20 = 2977,3153 is sea
        struct Coast;
        impl crate::webwalk::pathfinder::Flags for Coast {
            fn get(&self, x: i32, z: i32, _l: u8) -> u32 { if x < 2990 || z < 3165 { 0x200000 } else { 0 } }
        }
        let (src, hostile) = ((2997, 3173), (2997, 3172));
        let dirs = [(-1, -1), (0, 1), (1, 0)];
        let t = super::flee_tile(&Coast, 0, src, &dirs, 20, hostile, |d| super::flee_away(d.0, d.1, (0, -1)) || true, |_| true).unwrap();
        assert!(t.0 >= 2990 && t.1 >= 3165, "{t:?}");
        // the walkable-only ring: the first usable direction is taken as it is
        let t = super::flee_tile(&Coast, 0, src, &[(0, 1)], 20, hostile, |d| super::flee_away(d.0, d.1, (0, -1)), |_| true).unwrap();
        assert_eq!(t, (2997, 3193));
        // a dead end (boxed in) with no tile farther from the hostile: None
        struct Box1;
        impl crate::webwalk::pathfinder::Flags for Box1 { fn get(&self, x: i32, z: i32, _l: u8) -> u32 { if (x - 100).abs() > 1 || (z - 100).abs() > 1 { 0x200000 } else { 0 } } }
        assert_eq!(super::flee_tile(&Box1, 0, (100, 100), &[(1, 0)], 10, (99, 100), |_| true, |_| true), None);
    }
    #[test]
    fn flee_prefers_an_end_the_bot_can_leave_again() {
        // open ground; the hostile is west of us. East is the first direction, but its end is a pocket (end_ok false):
        // the flee takes the next direction whose end can be left again (Nia Cooper fled into the White Wolf pocket, 2026-12-09)
        struct Open;
        impl crate::webwalk::pathfinder::Flags for Open { fn get(&self, _x: i32, _z: i32, _l: u8) -> u32 { 0 } }
        let dirs = [(1, 0), (0, 1)];
        let t = super::flee_tile(&Open, 0, (100, 100), &dirs, 10, (99, 100), |_| true, |e| e.0 <= 105).unwrap();
        assert_eq!(t, (100, 110), "north: the east end is a pocket");
        assert_eq!(super::flee_tile(&Open, 0, (100, 100), &dirs, 10, (99, 100), |_| true, |_| true).unwrap(), (110, 100), "no pocket: the first direction as before");
        // every end a pocket: still flee (the farthest from the hostile), never stand and take the hits
        assert_eq!(super::flee_tile(&Open, 0, (100, 100), &[(1, 0)], 10, (99, 100), |_| true, |_| false).unwrap(), (110, 100));
    }
    #[test]
    fn flee_target_real_coast() {
        let Ok(m) = crate::webwalk::map::Map::load(&crate::webwalk::data_dir().join("collision.bin")) else { return };
        let ring = [(-1, -1), (0, 1), (1, 0), (-1, 0), (0, -1)];
        let t = super::flee_tile(&m, 0, (2997, 3173), &ring, 20, (2997, 3172), |d| super::flee_away(d.0, d.1, (0, -1)), |_| true).unwrap();
        eprintln!("real coast flee: {t:?}");
        assert!(m.standable(t.0, t.1, 0) && t != (2977, 3153));
    }
    #[test]
    fn flee_in_the_chicken_pen_finds_no_walk_tile() {
        // Ned Steel 2026-11-24: at 3231,3295 inside the fenced pen (door 3236,3295) every ring click ends where he stands
        let Ok(m) = crate::webwalk::map::Map::load(&crate::webwalk::data_dir().join("collision.bin")) else { return };
        let ring = [(1, 0), (-1, 0), (0, -1), (1, -1), (-1, -1)];
        assert_eq!(super::flee_tile(&m, 0, (3231, 3295), &ring, 20, (3231, 3296), |_| true, |_| true), None);
    }
    #[test]
    fn flee_never_heads_into_the_npc() {
        // npc directly south (0,-1): (-1,-1), (0,-1), (1,-1) are toward it, the rest are not
        assert!(!super::flee_away(-1, -1, (0, -1)) && !super::flee_away(0, -1, (0, -1)) && !super::flee_away(1, -1, (0, -1)));
        assert!(super::flee_away(0, 1, (0, -1)) && super::flee_away(1, 0, (0, -1)) && super::flee_away(-1, 0, (0, -1)));
    }
    #[test]
    fn casters_reach_beyond_melee() {
        // dark wizards cast from attackrange 5 (+1 slack); a jail guard and an unknown npc hit from next to us; a white
        // wolf (size 2) bites from next to its footprint, 2 from its SW tile
        assert!(super::attack_reach(174) >= 5 && super::attack_reach(172) >= 5, "{} {}", super::attack_reach(174), super::attack_reach(172));
        assert_eq!(super::attack_reach(917), 2);
        assert_eq!(super::attack_reach(97), 3);
        assert_eq!(super::attack_reach(60000), 2);
    }

    use super::*;

    /// Our plant not ripe ("The fruit isn't ready to be picked yet..."): stay beside it, retry fast, walk back if pushed off; a plant
    /// that is gone (picked / angry) ends the wait.
    #[test]
    fn unripe_plant_is_waited_beside() {
        let mut w = World::default();
        w.me.pos = Some((3200, 3200, 0));
        let plant = rs_proto::npc::Npc { nid: 5, ntype: NPC_PLANT, x: 3201, z: 3200, anim: 0, anim_n: 0, face: 0xffff };
        w.npcs.list = vec![plant];
        let mut ev = EventCtl::default();
        let none = std::collections::HashMap::new();
        assert!(matches!(ev.interrupt("Ivo Steel", &mut w, false, false, &none, &[5]).as_deref(), Some([Action::OpNpcId { nid: 5, .. }])), "first try");
        w.messages.push("The fruit isn't ready to be picked yet...".into());
        let p = ev.interrupt("Ivo Steel", &mut w, false, false, &none, &[5]);
        assert!(matches!(p.as_deref(), Some([Action::Wait { .. }])), "unripe: hold beside it, not the task: {p:?}");
        assert!(ev.log.iter().any(|l| l.contains("not ripe yet")));
        w.messages.clear();
        w.me.pos = Some((3206, 3200, 0)); // the task walked us off
        let p = ev.interrupt("Ivo Steel", &mut w, false, false, &none, &[5]);
        assert!(matches!(p.as_deref(), Some([Action::WalkNear(3201, 3200, 1)])), "back beside it: {p:?}");
        w.npcs.list.clear(); // picked / gone
        assert!(ev.interrupt("Ivo Steel", &mut w, false, false, &none, &[5]).is_none());
        assert!(ev.plant_wait.is_none());
    }

    /// An angry triffid (408) that is after us is fled from 8 tiles out, not at 3 (Otto Barite, Jasper, Tove Wright)
    #[test]
    fn angry_triffid_fled_from_afar() {
        let mut w = World::default();
        w.pid = Some(5);
        w.me.pos = Some((3200, 3200, 0));
        w.stats.insert(3, (1154, 10));
        w.npcs.list = vec![rs_proto::npc::Npc { nid: 9, ntype: NPC_ANGRY_TRIFFID, x: 3206, z: 3200, anim: 0, anim_n: 0, face: 5 + 32768 }];
        let mut ev = EventCtl::default();
        let p = ev.interrupt("Ivo Steel", &mut w, false, false, &std::collections::HashMap::new(), &[]);
        assert!(matches!(p.as_deref(), Some([Action::WalkNear(..)])), "{p:?}");
        assert!(ev.log.iter().any(|l| l.contains("danger (npc 408")), "{:?}", ev.log);
    }

    /// Someone else's strange plant: one try, "It's not here for you.", then left alone, even after it drops out of
    /// view and comes back (Ivo Steel picked one over and over, 2026-11-19).
    #[test]
    fn someone_elses_plant_is_left_alone() {
        let mut w = World::default();
        w.me.pos = Some((3200, 3200, 0));
        let plant = rs_proto::npc::Npc { nid: 5, ntype: NPC_PLANT, x: 3201, z: 3200, anim: 0, anim_n: 0, face: 0xffff };
        w.npcs.list = vec![plant];
        let mut ev = EventCtl::default();
        let none = std::collections::HashMap::new();
        let tried = |p: &Option<Vec<Action>>| p.as_ref().is_some_and(|v| v.iter().any(|a| matches!(a, Action::OpNpcId { nid: 5, .. })));
        assert!(tried(&ev.interrupt("Ivo Steel", &mut w, false, false, &none, &[5])), "first sight: try it");
        w.messages.push("It's not here for you.".into());
        assert!(!tried(&ev.interrupt("Ivo Steel", &mut w, false, false, &none, &[5])));
        w.messages.clear();
        w.npcs.list.clear(); // out of view a moment
        let _ = ev.interrupt("Ivo Steel", &mut w, false, false, &none, &[5]);
        w.npcs.list = vec![plant]; // back
        for _ in 0..3 { assert!(!tried(&ev.interrupt("Ivo Steel", &mut w, false, false, &none, &[5])), "not ours: never again"); }
    }

    /// "The fruit isn't ready" is said only to the plant's target: that bot claims it, so the others (the crafter, whose
    /// pick closes a trade window) are not sent to try it (Runelord lost a ~10 tick trade to Juno's plant #7477, 2026-12-11).
    #[test]
    fn unripe_answer_claims_the_plant() {
        let mut w = World::default();
        w.me.pos = Some((3200, 3200, 0));
        w.npcs.list = vec![rs_proto::npc::Npc { nid: 5, ntype: NPC_PLANT, x: 3201, z: 3200, anim: 0, anim_n: 0, face: 0xffff }];
        let mut ev = EventCtl::default();
        let none = std::collections::HashMap::new();
        let _ = ev.interrupt("Juno", &mut w, false, false, &none, &[5]);
        w.messages.push("The fruit isn't ready to be picked yet...".into());
        let _ = ev.interrupt("Juno", &mut w, false, false, &none, &[5]);
        assert!(ev.claims.contains(&(5, "fruit not ripe")), "{:?}", ev.claims);
    }

    #[test]
    fn strange_box_answers() {
        let mut w = World::default();
        // center = blue star (3063 + 2*(3*3+1) = 3083), side = red triangle (3063), top = yellow circle (3063 + 2*(2*3+2) = 3079)
        w.if_objects.insert(COM_CUBE_MODELS[0], 3083);
        w.if_objects.insert(COM_CUBE_MODELS[1], 3063);
        w.if_objects.insert(COM_CUBE_MODELS[2], 3079);
        w.texts.insert(COM_CUBE_QUESTION, "What colour is the Triangle?".into());
        for (i, t) in ["Blue", "Red", "Yellow"].iter().enumerate() { w.texts.insert(COM_CUBE_ANSWER_TEXT1 + i as u16, t.to_string()); }
        assert_eq!(cube_answer(&w), Some(1));
        w.texts.insert(COM_CUBE_QUESTION, "Which shape is Yellow?".into());
        for (i, t) in ["Star", "Triangle", "Circle"].iter().enumerate() { w.texts.insert(COM_CUBE_ANSWER_TEXT1 + i as u16, t.to_string()); }
        assert_eq!(cube_answer(&w), Some(2));
    }

    /// A re-plan mid-maze goes on from the room we stand in. The tiles the bots were stuck on (2026-11-17, each was
    /// re-planned from the start nearest it and walked at a first waypoint behind one-way doors) and the four starts:
    /// the plan walks to a waypoint of an exact maze route in our room, and the executor resumes the route there.
    #[test]
    fn maze_replans_from_our_room() {
        use crate::routes::Step;
        let routes = std::sync::Arc::new(crate::routes::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/routes.json")).unwrap());
        let stuck = [(2920, 4576), (2916, 4568), (2903, 4565), (2899, 4589), (2895, 4593), (2923, 4565), (2910, 4597), (2924, 4559), (2929, 4581)];
        for (x, z) in stuck.into_iter().chain(MAZE_STARTS) {
            let (name, rx, rz) = maze_resume(x, z).unwrap_or_else(|| panic!("{x},{z}: not in routes.json _maze"));
            let r = &routes[name];
            assert!(name.starts_with("maze_") && r.exact, "{name}");
            let i = r.steps.iter().rposition(|s| *s == Step::Walk(rx, rz)).unwrap_or_else(|| panic!("{rx},{rz}: no waypoint of {name}"));
            let mut w = World::default();
            w.me.pos = Some((x, z, 0));
            let p = EventCtl::default().interrupt("Tam Slater", &mut w, false, false, &Default::default(), &[]).expect("a maze plan");
            assert!(matches!(p.as_slice(), [Action::Dialog { .. }, Action::WalkTo(a, b), Action::Route(n), Action::OpLoc { id: 3634, .. }] if (*a, *b) == (rx, rz) && n == name), "{x},{z}: {p:?}");
            // on the waypoint the exact route goes on from step i: its next door is opened at once (a resume from step 0
            // walks back toward the start instead)
            let mut e = crate::exec::Exec::new(routes.clone(), Default::default());
            let mut o = crate::net::Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
            w.me.pos = Some((rx, rz, 0));
            e.set(vec![Action::Route(name.into())]);
            assert!(matches!(e.tick(&w, &mut o), crate::exec::Status::Running), "{x},{z}: {name}");
            match r.steps.get(i + 1) {
                Some(Step::Door { id, x: dx, z: dz }) => {
                    let mut d = crate::net::Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])); d.op_loc(1, *id, *dx, *dz, false);
                    assert_eq!(o.buf, d.buf, "{x},{z}: {name} must resume on its step {i} and open the door of step {}", i + 1);
                }
                None => {}
                Some(s) => panic!("{name} step {}: a door next (or the end), got {s:?}", i + 1),
            }
        }
        // the Old Man calling our name inside the maze is not answered: the plan stays the maze (Runelord, 2026-11-25)
        let mut w = World::default();
        w.me.pos = Some((2895, 4580, 0));
        w.npc_said.push((13647, NPC_OLD_MAN, "Tam Slater, you need to reach the centre".into()));
        let p = EventCtl::default().interrupt("Tam Slater", &mut w, false, false, &Default::default(), &[]).expect("a maze plan");
        assert!(matches!(p.first(), Some(Action::Dialog { .. })) && p.iter().any(|a| matches!(a, Action::Route(_))), "{p:?}");
        // the old plan from Tam Slater's tile: maze_0 (nearest start) from step 0, a walk sent at once, for 30+ min
        let (mut e, mut o, mut w) = (crate::exec::Exec::new(routes.clone(), Default::default()), crate::net::Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])), World::default());
        w.me.pos = Some((2895, 4593, 0));
        e.set(vec![Action::Route("maze_0".into())]);
        e.tick(&w, &mut o);
        assert!(!o.buf.is_empty(), "the old resume walks back toward step 0");
        assert!(maze_resume(2880, 4544).is_none() && maze_resume(3200, 3200).is_none(), "off the maze: no room");
    }

    /// an ordinary npc (a nasty tree, 152) hitting us beside our work: (bot, the npc's nid)
    fn attacked(face_us: bool) -> World {
        let mut w = World::default();
        w.me.pos = Some((3100, 3340, 0));
        w.pid = Some(7);
        w.hurt_at = Some(Instant::now());
        w.npcs.list = vec![rs_proto::npc::Npc { nid: 40, ntype: 152, x: 3101, z: 3340, anim: 0, anim_n: 0, face: if face_us { 7 + 32768 } else { 0xffff } }];
        w
    }
    fn flees(p: &Option<Vec<Action>>) -> bool { matches!(p.as_deref(), Some([Action::WalkNear(..)]) | Some([Action::Travel(..)])) }

    /// upstairs (the Cutler's room, level 1) a flee is a webwalk Travel down to level 0, not a same-floor walk
    #[test]
    fn upstairs_flee_travels_down() {
        let none = std::collections::HashMap::new();
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        let mut w = attacked(true);
        w.me.pos = Some((3218, 3418, 1)); w.npcs.list[0].x = 3217; w.npcs.list[0].z = 3417;
        let p = ev.interrupt("Lux Carter", &mut w, false, true, &none, &[]);
        assert!(matches!(p.as_deref(), Some([Action::Travel(crate::webwalk::render::Goal::Near { level: 0, .. })])), "{p:?}");
    }

    /// a Woodcutter hurt by a facing npc flees, says so, and reports where it was attacked; not when unhurt or not faced
    #[test]
    fn gatherer_flees_an_attacking_npc() {
        let none = std::collections::HashMap::new();
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        let mut w = attacked(true);
        let p = ev.interrupt("Max Miller", &mut w, false, true, &none, &[]);
        assert!(flees(&p), "{p:?}");
        assert!(ev.log.iter().any(|l| l.starts_with("flee (attacked by npc 152")), "{:?}", ev.log);
        assert_eq!(ev.fled_from, Some((152, 3101, 3340)));
        assert!(ev.flee_note() != "none", "the DIED line shows the flee");
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        assert!(!flees(&ev.interrupt("Max Miller", &mut attacked(false), false, true, &none, &[])), "not facing us: not ours");
        let mut w = attacked(true); w.hurt_at = None;
        assert!(!flees(&ev.interrupt("Max Miller", &mut w, false, true, &none, &[])), "not hurt: nothing to leave");
    }

    /// the angry drunken dwarf (956, face ffff) beside its owner hurting him: flee; unhurt: leave it to the talk logic
    #[test]
    fn angry_dwarf_is_fled() {
        let mut owners = std::collections::HashMap::new();
        owners.insert(40u16, "Fen Cooper".to_string());
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        let mut w = attacked(false);
        w.npcs.list[0].ntype = 956;
        assert!(flees(&ev.interrupt("Fen Cooper", &mut w, false, true, &owners, &[])));
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        let mut w = attacked(false); w.npcs.list[0].ntype = 956; w.hurt_at = None;
        assert!(!flees(&ev.interrupt("Fen Cooper", &mut w, false, true, &owners, &[])), "unhurt: not hostile yet");
    }

    /// a call heard mid-trade is still answered, and again after the order is cancelled
    #[test]
    fn dwarf_call_survives_trade_and_cancel() {
        let none = std::collections::HashMap::new();
        let mut w = attacked(false); w.npcs.list[0].ntype = 956; w.hurt_at = None;
        w.npc_said.push((w.npcs.list[0].nid, 956, "'Ello der Talc! *hic*".into()));
        let mut ev = EventCtl::default();
        assert!(ev.interrupt("Talc", &mut w, true, false, &none, &[]).is_some(), "answered mid-trade");
        ev.untalk();
        assert!(ev.interrupt("Talc", &mut w, false, false, &none, &[]).is_some(), "asked again after the cancel");
        assert!(ev.interrupt("Talc", &mut w, false, false, &none, &[]).is_none(), "once talked: not again");
    }

    /// an owned river troll (391) appears 6 tiles off, face ffff, nothing hurt yet: a far (20 tile) flee (Bram Thatch, 2026-11-24)
    #[test]
    fn owned_guardian_far_flee() {
        let mut owners = std::collections::HashMap::new();
        owners.insert(40u16, "Bram Thatch".to_string());
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        let mut w = attacked(false); w.hurt_at = None;
        w.npcs.list[0].ntype = 391; w.npcs.list[0].x = 3106;
        let p = ev.interrupt("Bram Thatch", &mut w, false, true, &owners, &[]);
        match p.as_deref() { Some([Action::WalkNear(x, z, _)]) => {
            // graph-independent: with the webwalk graph loaded flee_tile keeps a BFS end >= far/2 away and farther from the hostile than we are; without it, the nominal far tile
            let cheb = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs().max((a.1 - b.1).abs());
            let t = (*x as i32, *z as i32);
            assert!(cheb(t, (3100, 3340)) >= 10, "far from start: {t:?}");
            assert!(cheb(t, (3106, 3340)) > 6, "farther from the guardian than we were: {t:?}");
        }, o => panic!("{o:?}") }
    }

    /// Other bots' random events do not touch us: their plant, angry triffid and guardian near us (owned by someone else, facing
    /// someone else) draw no keep-clear, no flee; ours (owner registry) or one facing our slot does.
    #[test]
    fn others_events_are_ignored_ours_are_not() {
        let mut owners = std::collections::HashMap::new();
        for nid in [40u16, 41, 42] { owners.insert(nid, "Other Bot".to_string()); }
        let mk = |ntype: u16, nid: u16, x: i32, face: u16| rs_proto::npc::Npc { nid, ntype, x, z: 3340, anim: 0, anim_n: 0, face };
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        let mut w = attacked(false); w.hurt_at = None;
        w.npcs.list = vec![mk(NPC_PLANT, 40, 3102, 0xffff), mk(NPC_ANGRY_TRIFFID, 41, 3104, 9 + 32768), mk(391, 42, 3105, 9 + 32768)];
        assert!(ev.interrupt("Ivo Steel", &mut w, false, false, &owners, &[]).is_none(), "others' events: no reaction");
        assert!(ev.interrupt("Ivo Steel", &mut w, false, false, &owners, &[]).is_none());
        // ours by the registry
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        assert!(flees(&ev.interrupt("Other Bot", &mut w, false, false, &owners, &[])), "ours: flee");
        // not in the registry but facing our slot (pid 7)
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        w.npcs.list = vec![mk(NPC_ANGRY_TRIFFID, 43, 3104, 7 + 32768)];
        assert!(flees(&ev.interrupt("Ivo Steel", &mut w, false, false, &owners, &[])), "facing us: flee");
    }

    /// a flee that leaves us still hit is retried after 3 s, not 8 (tree spirit 438, Finn Fletch 2026-11-23)
    #[test]
    fn reflee_when_still_hit() {
        let none = std::collections::HashMap::new();
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        let mut w = attacked(true);
        w.npcs.list[0].ntype = 438;
        assert!(flees(&ev.interrupt("Finn Fletch", &mut w, false, true, &none, &[])));
        assert!(!flees(&ev.interrupt("Finn Fletch", &mut w, false, true, &none, &[])), "right after: no");
        // (the stamps are set together, right before the call: "hurt within 2 s" must not depend on how long the test thread was descheduled)
        ev.fled = Some(Instant::now() - Duration::from_secs(4));
        w.hurt_at = Some(Instant::now());
        assert!(flees(&ev.interrupt("Finn Fletch", &mut w, false, true, &none, &[])), "hit again 4 s on: flee again");
    }

    /// the widened match: a facing npc just outside its reach (4 tiles, "hurt, no flee" 2026-11-22) is fled when hurt within 3 s;
    /// not hurt 5 s ago, not the mugger in its zone, not a thief's mark, not poison
    #[test]
    fn widened_attacker_match() {
        let none = std::collections::HashMap::new();
        let far = || { let mut w = attacked(true); w.npcs.list[0].x = 3104; w };
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        assert!(flees(&ev.interrupt("Max Miller", &mut far(), false, true, &none, &[])), "distance 4, hurt now");
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        let mut w = far(); w.hurt_at = Some(Instant::now() - Duration::from_secs(5));
        assert!(!flees(&ev.interrupt("Max Miller", &mut w, false, true, &none, &[])), "hurt 5 s ago");
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        let mut w = far(); w.npcs.list[0].x = 3103; w.npcs.list[0].ntype = NPC_MUGGER; w.me.pos = Some((3253, 3401, 0)); w.npcs.list[0].x = 3256; w.npcs.list[0].z = 3401;
        w.stats.insert(3, (1154, 9));
        assert!(flees(&ev.interrupt("Max Miller", &mut w, false, true, &none, &[])), "a mugger hit at hp 9 flees");
        // a Miner at Aubury's door: the teleport is the flee at hp 8, the walk (20 tiles) at hp 3
        let mut ev = EventCtl { flee_attackers: true, mugger_teleport: true, ..Default::default() };
        w.stats.insert(3, (1154, 8));
        assert!(!flees(&ev.interrupt("Max Miller", &mut w, false, true, &none, &[])), "miner, mugger hit, hp 8: teleport, no flee");
        let mut ev = EventCtl { flee_attackers: true, mugger_teleport: true, ..Default::default() };
        w.stats.insert(3, (1154, 3));
        assert!(flees(&ev.interrupt("Max Miller", &mut w, false, true, &none, &[])), "miner, hp 3: flee");
        let mut ev = EventCtl { flee_attackers: true, mugger_teleport: true, ..Default::default() };
        ev.mugger_tp_since = Some(Instant::now() - Duration::from_secs(13));
        w.stats.insert(3, (1154, 8));
        assert!(flees(&ev.interrupt("Max Miller", &mut w, false, true, &none, &[])), "the teleport didn't take in 12 s: flee");
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        let mut thief = EventCtl { flee_attackers: true, ..Default::default() };
        thief.note_target(Some(40));
        assert!(!flees(&thief.interrupt("Kit Thief", &mut far(), false, true, &none, &[])), "a thief's mark");
        let mut ev = EventCtl { flee_attackers: true, ..Default::default() };
        let mut w = far(); w.poison = Some(crate::world::Poison { sev: 10, at: w.frames, hits: 0 });
        assert!(!flees(&ev.interrupt("Max Miller", &mut w, false, true, &none, &[])), "poison damage");
    }

    /// a Duelist (flee_attackers off) fights its target; a thief stunned by its own mark keeps picking, but still flees
    /// anything else that hits it
    #[test]
    fn fighters_and_stunned_thieves_stay() {
        let none = std::collections::HashMap::new();
        let mut duel = EventCtl::default();
        duel.note_target(Some(40));
        assert!(duel.interrupt("Ivo Steel", &mut attacked(true), false, true, &none, &[]).is_none());
        let mut thief = EventCtl { flee_attackers: true, ..Default::default() };
        thief.note_target(Some(40)); // our pickpocket mark
        thief.note_target(None);     // between picks: the exemption outlives the op
        assert!(thief.interrupt("Kit Thief", &mut attacked(true), false, true, &none, &[]).is_none(), "stunned by our mark");
        let mut w = attacked(true); w.npcs.list[0].nid = 41; // someone else
        assert!(flees(&thief.interrupt("Kit Thief", &mut w, false, true, &none, &[])));
    }

    /// only a Thief (poison_care off) ignores its stunning mark: a gatherer pickpocketing for a fare flees it
    #[test]
    fn non_thief_flees_its_mark() {
        let none = std::collections::HashMap::new();
        let mut g = EventCtl { flee_attackers: true, poison_care: true, ..Default::default() };
        g.note_target(Some(40));
        assert!(flees(&g.interrupt("Cy Hewer", &mut attacked(true), false, true, &none, &[])));
    }

    /// a flee walk that times out short of its tile is not a job failure; any other walk failure still is
    #[test]
    fn flee_walk_ending_short_is_not_a_failure() {
        use crate::exec::{Action, Fail};
        let mut e = EventCtl::default();
        e.flee_to = Some((3247, 3222, std::time::Instant::now()));
        let fail = |a: Action| Fail::new("walk near 3247,3222 timed out at Some((3247, 3225, 0))".into(), Some(a));
        assert!(e.flee_ended_short(&fail(Action::WalkNear(3247, 3222, 3))));
        assert!(!e.flee_ended_short(&fail(Action::WalkNear(3226, 3222, 3))), "the job's own walk still fails");
        e.flee_to = None;
        assert!(!e.flee_ended_short(&fail(Action::WalkNear(3247, 3222, 3))));
    }

    /// a 10-hp Woodcutter poisoned 20 s ago (13 due, peril): eats the strange fruit it kept, then (none held) rests
    /// until the poison runs out instead of walking back to work; a Thief (poison_care off) and a healthy bot don't
    #[test]
    fn poisoned_gatherer_cures_or_rests() {
        let none = std::collections::HashMap::new();
        let poisoned = |hp: u8, secs: u64, fruit: bool| {
            let mut w = World::default();
            w.me.pos = Some((3165, 3482, 0));
            w.inv.slots = vec![None; 28];
            if fruit { w.inv.slots[3] = Some((OBJ_TRIFFID_FRUIT, 1)); }
            w.stats.insert(3, (1154, hp)); // base 10
            w.poison = Some(crate::world::Poison { sev: crate::world::POISON_PRIOR, at: 0, hits: 0 });
            w.frames = secs * 10 / 6;
            w
        };
        let mut ev = EventCtl { flee_attackers: true, poison_care: true, ..Default::default() };
        let p = ev.interrupt("Siv Tanner", &mut poisoned(10, 20, true), false, true, &none, &[]);
        assert!(matches!(p.as_deref(), Some([Action::OpHeld { obj: OBJ_TRIFFID_FRUIT, .. }])), "{p:?}");
        assert!(ev.interrupt("Siv Tanner", &mut poisoned(10, 20, true), false, true, &none, &[]).is_none(), "one eat per 3 s");
        let mut ev = EventCtl { flee_attackers: true, poison_care: true, ..Default::default() };
        let hp = poisoned(10, 40, false).poison_left() as u8 + 2; // in peril, but due < hp - 1: resting survives
        let mut w = poisoned(hp, 40, false);
        let p = ev.interrupt("Siv Tanner", &mut w, false, true, &none, &[]);
        assert!(matches!(p.as_deref(), Some([Action::Wait { until: Cond::PoisonOver, timeout }]) if *timeout >= 140), "{p:?}");
        assert!(ev.log.iter().any(|l| l.contains("resting 161 s until it runs out")), "{:?}", ev.log);
        assert!(ev.interrupt("Siv Tanner", &mut w, false, true, &none, &[]).is_none(), "one rest per poison");
        // due >= hp - 1 with no food: resting is death, so shed everything but the tools (the death rule keeps the 3 priciest)
        let mut ev = EventCtl { flee_attackers: true, poison_care: true, ..Default::default() };
        let mut ore = poisoned(10, 0, false); ore.inv.slots[0] = Some((1265, 1)); ore.inv.slots[1] = Some((436, 9));
        let p = ev.interrupt("Otto Barite", &mut ore, false, true, &none, &[]);
        assert!(matches!(p.as_deref(), Some([Action::Drop { keep }]) if keep == &vec![1265]), "{p:?}");
        assert!(ev.log.iter().any(|l| l.starts_with("lethal poison: keeping tools [1265], dropping 1 items")), "{:?}", ev.log);
        // Jasper (hp 9, due 15): the next tick inside the 45 s debounce must not turn into a rest
        let mut w = poisoned(9, 0, false); w.inv.slots[1] = Some((436, 9));
        let p = ev.interrupt("Jasper", &mut w, false, true, &none, &[]);
        assert!(matches!(p.as_deref(), Some([Action::Drop { .. }])) || p.is_none(), "{p:?}");
        let p = ev.interrupt("Jasper", &mut w, false, true, &none, &[]);
        assert!(p.is_none(), "debounced shed is left running, never a rest: {p:?}");
        assert!(!ev.log.iter().any(|l| l.contains("resting") && l.contains("hp 9")), "{:?}", ev.log);
        // a Thief's death is its heal; a bot with hp well over the poison due just works on; trading: never
        let mut thief = EventCtl { flee_attackers: true, ..Default::default() };
        assert!(thief.interrupt("Tam Thief", &mut poisoned(8, 40, true), false, true, &none, &[]).is_none());
        let mut ev = EventCtl { flee_attackers: true, poison_care: true, ..Default::default() };
        let mut w = poisoned(10, 150, true); // 2 due
        assert!(ev.interrupt("Siv Tanner", &mut w, false, true, &none, &[]).is_none(), "2 due at hp 10: no peril");
        assert!(ev.interrupt("Siv Tanner", &mut poisoned(5, 20, true), true, true, &none, &[]).is_none(), "not mid-trade");
    }
}
