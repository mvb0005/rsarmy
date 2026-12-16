//! Generic step executor: a bot's role builds a queue of `Action`s; `Exec::tick` drives the current one from the
//! world model and reports Done/Failed. Every action has an explicit success condition and a timeout, so a bot can
//! never hang silently: failures surface to the role, which re-plans from where the bot actually is.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::net::Out;
use crate::routes::{Route, Step};
use crate::world::{Region, World};

#[derive(Debug, Clone)]
pub enum Cond {
    Has(u16),
    Worn(u16),
    /// at least n of this obj in the inventory (a shop run for several runes; added for waterfall)
    AtLeast(u16, u32),
    Lacks(u16),
    InvFull,
    /// at most n free inventory slots
    FreeAtMost(usize),
    Region(Region),
    NotRegion(Region),
    Level(u8),
    /// current hitpoints at least this (quest::survive's low-hp gate: eat or rest until safe)
    HpAtLeast(u8),
    /// no poison damage left to come (World::poison_left)
    PoisonOver,
    /// no longer on this floor: another level, or crossed between underground (z ≥ 6400) and the surface
    LeftFloor(u8, bool),
    Near(i32, i32, i32),
    /// the loc this player is shown on (x, z) is no longer `id` (a per-player patch view moved on: task::farming waits
    /// for it, or the next plan reads the stale view and re-ops a patch that already changed)
    LocNot(i32, i32, u16),
    /// the per-player patch view on (x, z) is this loc (shape 10, the patch's centrepiece): an action that walks a
    /// patch through several views (raking: weeds 0, 1, 2, clear) ends on the last one, not the first change
    PatchShows(i32, i32, u16),
    /// a game message containing this text arrived after the action started
    Msg(&'static str),
    /// a game message containing this text arrived after message number `seq` (World::msg_seq when the step was
    /// planned): spans the step's actions, so a result printed after a chat closes (p_delay, then mes) is still
    /// waited for by the next action (added for mcannon: railing and cannon repairs that randomly fail)
    MsgAfter(u64, &'static str),
    ChatOpen,
    /// this main interface is open (e.g. the bank: the mule idles with it open)
    MainIf(u16),
    /// fewer than n of this obj in the inventory (one cook, one craft: the item was used up)
    CountBelow(u16, u32),
    /// this component's text arrived after frame f (a quest journal opened by this action)
    TextAfter(u16, u64),
    /// a ground stack of this obj is visible within r tiles (a kill's drop: quest Do::Kill)
    ObjNear(u16, i32),
    /// no npc of this type within r of (x, z) (killed, or wandered off)
    NpcGone(u16, i32, i32, i32),
    /// the npc with this index is gone from view (killed, or wandered off)
    NpcIdGone(u16),
    /// our tile is outside this box (x0..=x1, z0..=z1) on any level: a door walked us out of a room
    OutsideBox(i32, i32, i32, i32),
    Any(Vec<Cond>),
    All(Vec<Cond>),
}

impl Cond {
    pub fn eval(&self, w: &World, since_msg: u64) -> bool {
        match self {
            Cond::Has(o) => w.has(*o),
            Cond::Worn(o) => w.worn.count(*o) > 0,
            Cond::AtLeast(o, n) => w.inv.count(*o) >= *n,
            Cond::Lacks(o) => !w.has(*o),
            Cond::InvFull => w.free_slots() == 0,
            Cond::FreeAtMost(n) => w.free_slots() <= *n,
            Cond::Region(r) => w.region() == *r,
            Cond::MainIf(i) => w.main_if == Some(*i),
            Cond::NotRegion(r) => w.region() != *r && w.region() != Region::Unknown,
            Cond::Level(l) => w.pos().is_some_and(|p| p.2 == *l),
            Cond::HpAtLeast(n) => w.level(3) >= *n,
            Cond::PoisonOver => w.poison_left() == 0,
            Cond::LeftFloor(l, ug) => w.pos().is_some_and(|p| p.2 != *l || (p.1 >= 6400) != *ug),
            Cond::Near(x, z, d) => w.dist(*x, *z) <= *d,
            Cond::LocNot(x, z, id) => w.loc_changed(*x, *z) != Some(*id),
            Cond::PatchShows(x, z, id) => w.loc_changed_shape(*x, *z, 10) == Some(*id),
            Cond::Msg(m) => w.msg_since(since_msg, m),
            Cond::MsgAfter(seq, m) => w.msg_since(*seq, m),
            Cond::ChatOpen => w.chat.is_some(),
            Cond::CountBelow(o, n) => w.inv.count(*o) < *n,
            Cond::TextAfter(c, f) => w.text_frame.get(c).is_some_and(|t| t > f),
            Cond::ObjNear(o, r) => w.nearest_obj(&[*o]).is_some_and(|(x, z, _, _)| w.dist(x, z) <= *r),
            Cond::NpcGone(t, x, z, r) => !w.npcs.list.iter().any(|n| n.ntype == *t && (n.x - x).abs().max((n.z - z).abs()) <= *r),
            Cond::NpcIdGone(nid) => !w.npcs.list.iter().any(|n| n.nid == *nid),
            Cond::OutsideBox(x0, x1, z0, z1) => w.pos().is_some_and(|(x, z, _)| x < *x0 || x > *x1 || z < *z0 || z > *z1),
            Cond::Any(cs) => cs.iter().any(|c| c.eval(w, since_msg)),
            Cond::All(cs) => cs.iter().all(|c| c.eval(w, since_msg)),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Action {
    Route(String),
    /// go anywhere (webwalk: a cached render of the whole trip, doors, stairs, boats, teleports, run as a tick
    /// timeline: swarm::travel). Done when the bot stands in the goal.
    Travel(crate::webwalk::render::Goal),
    WalkTo(i32, i32),
    /// walk until within `d` tiles (tile may be occupied / unreachable exactly)
    WalkNear(i32, i32, i32),
    /// one loc op send, then finish (for scripted interactions where progress happens asynchronously)
    OpLocOnce { op: u8, id: u16, x: i32, z: i32, timeout: u64 },
    OpLoc { op: u8, id: u16, x: i32, z: i32, until: Cond, timeout: u64, resend: u64 },
    UseOnLoc { id: u16, x: i32, z: i32, obj: u16, until: Cond, timeout: u64 },
    /// a per-player loc (a farming patch, task::farming): op `op` on it, or use `obj` on it (OPLOCU). Every send names
    /// the type this player is shown on the tile (World::loc_changed; `base` until a view arrived): the server drops
    /// an op on a type it didn't show us. Tick-exact: the first send goes out at once, even mid-step (the server paths
    /// to the patch), and the caller ends it on the effect so the next op goes on that frame (tick-perfect skill). The
    /// fallback resend waits PATCH_RESEND with nothing changed (a stale type, a level-up box).
    PatchOp { op: u8, obj: Option<u16>, base: u16, x: i32, z: i32, until: Cond, timeout: u64 },
    /// one inventory-grid button (INV_BUTTON op 1-5) on component `com`'s slot holding `obj` (the tool leprechaun's
    /// store and its side panel); resent every 3 s until `until`
    InvButton { op: u8, obj: u16, slot: usize, com: u16, until: Cond, timeout: u64 },
    OpNpc { op: u8, ntype: u16, until: Cond, timeout: u64 },
    /// op a specific npc (by index): random-event npcs that call *our* name
    OpNpcId { op: u8, nid: u16, until: Cond, timeout: u64 },
    /// cast a spell (its magic-tab component) on this npc; resent every 3 s until `until` (a rune used up: one cast)
    CastOnNpc { spell: u16, nid: u16, until: Cond, timeout: u64 },
    /// click through chat; when a choice box is open pick the first option containing one of `choices`
    Dialog { choices: Vec<&'static str>, until: Cond, timeout: u64 },
    Drop { keep: Vec<u16> },
    Wait { until: Cond, timeout: u64 },
    /// take a ground stack of `obj` at (x, z) (OPOBJ3); done when it's gone from that tile
    TakeObj { x: i32, z: i32, obj: u16, timeout: u64 },
    /// use an inventory item on a ground item (OPOBJU), resent every 4 s until `until`
    UseOnObj { x: i32, z: i32, obj: u16, use_obj: u16, until: Cond, timeout: u64 },
    AcceptDesign,
    /// open a shop (OPNPC3), sell every item in `sell` one at a time, then buy `buy` (obj, shop slot) until `until`
    Shop { npc: u16, sell: Vec<u16>, buy: Option<(u16, usize)>, until: Cond, timeout: u64 },
    /// open the bank at a booth (op2) and withdraw all of `obj`
    Bank { booth: (u16, i32, i32), obj: u16, until: Cond, timeout: u64 },
    /// open the bank at a booth (op2), run `ops` in order (one per tick), close it
    BankOps { booth: (u16, i32, i32), ops: Vec<BankOp>, timeout: u64 },
    /// click an interface button (IF_BUTTON: a quest-list entry opens its journal); resent every 3 s until `until`
    Button { com: u16, until: Cond, timeout: u64 },
    /// a staff cheat (`::tele …`): TEST WORLDS ONLY (questbot --teleport); resent every 3 s until `until`
    Cheat { cmd: String, until: Cond, timeout: u64 },
    /// use a held `obj` on the nearest npc of `ntype` (OPNPCU: shears on a sheep, a bucket on a cow); resent every 3 s
    /// until `until`; dismisses an objbox ("You get some wool.") first
    UseOnNpc { ntype: u16, obj: u16, until: Cond, timeout: u64 },
    /// use held `obj` on held `onto` (OPHELDU: poison on fish food); resent every 3 s until `until`
    UseOnHeld { obj: u16, onto: u16, until: Cond, timeout: u64 },
    /// fletch every held `log`: use the knife on it, pick `button` (a Make X) in the chat make-menu `menu`, answer the
    /// count with the logs held, then send nothing while the server's weak queue works through them (any click closes
    /// the modal and clears it). No log used for 4 s (a level-up box, a stray click): use the knife again. Done when no
    /// `log` is left.
    Fletch { knife: u16, log: u16, menu: u16, button: u16, timeout: u64 },
    /// the same Make X batch started by using the held `item` on a loc (soft clay on the potter's wheel, crafting.rs2 craft_pottery_interface:
    /// a skill_multi3 menu): pick `button`, answer the count with every `item` held, then let the weak queue run. Done when no `item` is left.
    MakeAtLoc { id: u16, x: i32, z: i32, item: u16, menu: u16, button: u16, timeout: u64 },
    /// op1 a held item (OPHELD1: read, dig); resent every 3 s until `until`
    OpHeld { obj: u16, until: Cond, timeout: u64 },
    /// wield/wear a held item (OPHELD2), e.g. ghostspeak amulet
    Wield { obj: u16, until: Cond, timeout: u64 },
    /// take a worn item off (op1 on wornitems:wear, its wear slot); resent every 3 s until `until` (added for waterfall:
    /// Glarial's tomb refuses anyone carrying or wearing weapons or armour)
    Unwield { obj: u16, until: Cond, timeout: u64 },
    /// added for death (quest/death.rs): one round of Harold's dice after the talk that offered to gamble. Answers the
    /// count dialog (newer than `after`) with `bet`, presses Roll once the interface reads "Your roll...", continues
    /// past "You win!"/"You lose!" and any chat; done on the payout message with nothing open.
    Dice { bet: u32, after: u64, timeout: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum BankOp {
    /// deposit every `obj` we carry (bank_side:inv INV_BUTTON4; certs are un-noted on deposit)
    DepositAll(u16),
    /// withdraw all of `obj`, as notes if `noted` (bank_main:com_93 sets %bankcert; it resets on every open);
    /// done once `got` (the obj that lands in the inventory) is held, or the bank has none
    /// (unnoted: done when the inventory is full or the bank ran out). Skipped when the bank holds fewer than `min`.
    Withdraw { obj: u16, got: u16, noted: bool, min: u32 },
    /// withdraw exactly one `obj` (bank_main:inv INV_BUTTON1); skipped once held or when the bank has none
    WithdrawOne(u16),
    /// withdraw in chunks of 10, 5 and 1 until `n` are held (or the bank runs out, or the pack is full): an exact count. Withdraw-all
    /// of food overfilled the pack ("You don't have enough inventory space to withdraw that many."), the full pack sent
    /// the next plan to bank the food again, and Tam and Lux Steel cycled between booth and pack for 2 h with no failure
    /// (2026-11-19)
    WithdrawN { obj: u16, n: u32 },
}

impl Action {
    /// short kind name for metrics
    pub fn kind(&self) -> &'static str {
        match self {
            Action::Route(_) => "route", Action::Travel(_) => "travel", Action::WalkTo(..) => "walk_to", Action::WalkNear(..) => "walk_near", Action::OpLocOnce { .. } => "op_loc_once", Action::OpLoc { .. } => "op_loc",
            Action::UseOnLoc { .. } => "use_on_loc", Action::PatchOp { .. } => "patch_op", Action::InvButton { .. } => "inv_button", Action::OpNpc { .. } => "op_npc", Action::OpNpcId { .. } => "op_npc_id", Action::CastOnNpc { .. } => "cast_on_npc", Action::UseOnNpc { .. } => "use_on_npc", Action::TakeObj { .. } => "take_obj", Action::UseOnObj { .. } => "use_on_obj",
            Action::Dialog { .. } => "dialog", Action::Dice { .. } => "dice", Action::Drop { .. } => "drop", Action::Wait { .. } => "wait", Action::AcceptDesign => "accept_design",
            Action::Shop { .. } => "shop", Action::Bank { .. } => "bank", Action::BankOps { .. } => "bank_ops", Action::Button { .. } => "button", Action::Cheat { .. } => "cheat", Action::UseOnHeld { .. } => "use_on_held", Action::Fletch { .. } => "fletch", Action::MakeAtLoc { .. } => "make_at_loc", Action::OpHeld { .. } => "op_held",
            Action::Wield { .. } => "wield", Action::Unwield { .. } => "unwield",
        }
    }
    pub fn label(&self) -> String {
        match self {
            Action::Route(r) => format!("walk {r}"),
            Action::Travel(g) => format!("travel to {}", g.key()),
            Action::WalkTo(x, z) => format!("walk to {x},{z}"),
            Action::WalkNear(x, z, d) => format!("walk near {x},{z} (≤{d})"),
            Action::OpLocOnce { op, id, .. } => format!("op{op} loc {id} (once)"),
            Action::OpLoc { op, id, .. } => format!("op{op} loc {id}"),
            Action::UseOnLoc { id, obj, .. } => format!("use {obj} on loc {id}"),
            Action::PatchOp { op, obj: None, base, x, z, .. } => format!("op{op} patch {base} at {x},{z}"),
            Action::PatchOp { obj: Some(o), base, x, z, .. } => format!("use {o} on patch {base} at {x},{z}"),
            Action::InvButton { op, obj, slot, com, .. } => format!("inv button {op} on {com} slot {slot} ({obj})"),
            Action::OpNpc { op, ntype, .. } => format!("op{op} npc {ntype}"),
            Action::OpNpcId { op: 3, nid, .. } => format!("pickpocket npc #{nid}"),
            Action::OpNpcId { op, nid, .. } => format!("event: op{op} npc #{nid}"),
            Action::CastOnNpc { spell, nid, .. } => format!("cast {spell} on npc #{nid}"),
            Action::UseOnNpc { ntype, obj, .. } => format!("use {obj} on npc {ntype}"),
            Action::TakeObj { x, z, obj, .. } => format!("take {obj} at {x},{z}"),
            Action::UseOnObj { x, z, obj, use_obj, .. } => format!("use {use_obj} on obj {obj} at {x},{z}"),
            Action::Dialog { .. } => "dialogue".into(),
            Action::Dice { bet, .. } => format!("dice, bet {bet}"),
            Action::Drop { .. } => "drop junk".into(),
            Action::Wait { .. } => "wait".into(),
            Action::AcceptDesign => "accept character design".into(),
            Action::Shop { npc, .. } => format!("shop at npc {npc}"),
            Action::Bank { obj, .. } => format!("bank: withdraw {obj}"),
            Action::BankOps { booth, ops, .. } => format!("bank at booth {} ({},{}): {ops:?}", booth.0, booth.1, booth.2),
            Action::Button { com, .. } => format!("button {com}"),
            Action::Cheat { cmd, .. } => format!("::{cmd}"),
            Action::UseOnHeld { obj, onto, .. } => format!("use {obj} on {onto}"),
            Action::Fletch { log, button, .. } => format!("fletch {log} ({button})"),
            Action::MakeAtLoc { id, item, button, .. } => format!("make from {item} at loc {id} ({button})"),
            Action::OpHeld { obj, .. } => format!("op1 held {obj}"),
            Action::Wield { obj, .. } => format!("wield {obj}"),
            Action::Unwield { obj, .. } => format!("unwield {obj}"),
        }
    }
}

pub enum Status { Idle, Running, Done, Failed(Fail) }

/// What failed, typed (docs/TOOLKIT.md: tools own their outcomes). `action` is the action that failed, so callers match
/// on it (`Some(Action::OpLoc { id, x, z, .. })`) instead of parsing `why`. `why` is the text every log line and
/// bots/tools/triage.py read: it is unchanged (`Fail` derefs to it and prints as it).
#[derive(Debug, Clone)]
pub struct Fail { pub why: String, pub kind: FailKind, pub action: Option<Action> }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailKind { /** past its own timeout */ Timeout, /** past the wrapper's deadline */ Wedged, /** the open bank has none of the item: not a failure, the planner re-plans from the bank snapshot (World::bank_lacks) */ BankLacks, /** the mountain guard refused a walk: no failure, the bot is gated to army::fare_gate (army::gate_mountain) */ Mountain, Other }
impl Fail {
    pub fn new(why: String, action: Option<Action>) -> Self {
        let kind = if why.starts_with("wedged") { FailKind::Wedged } else if why.starts_with("bank lacks") { FailKind::BankLacks } else if why.contains("crosses White Wolf Mountain") { FailKind::Mountain } else if why.contains("timed out") { FailKind::Timeout } else { FailKind::Other };
        Fail { why, kind, action }
    }
    /// the resource loc of a failed loc op (op_loc / op_loc_once / use_on_loc)
    pub fn loc(&self) -> Option<(u16, i32, i32)> {
        match self.action { Some(Action::OpLoc { id, x, z, .. } | Action::OpLocOnce { id, x, z, .. } | Action::UseOnLoc { id, x, z, .. } | Action::PatchOp { base: id, x, z, .. }) => Some((id, x, z)), _ => None }
    }
}
impl From<String> for Fail { fn from(why: String) -> Self { Fail::new(why, None) } }
impl From<&str> for Fail { fn from(why: &str) -> Self { Fail::new(why.to_string(), None) } }
impl std::ops::Deref for Fail { type Target = str; fn deref(&self) -> &str { &self.why } }
impl std::fmt::Display for Fail { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.why) } }
impl PartialEq<&str> for Fail { fn eq(&self, o: &&str) -> bool { self.why == *o } }

#[derive(Default)]
struct St {
    started: Option<Instant>,
    msg0: u64,
    last_send: Option<Instant>,
    idx: usize,
    leg_started: Option<Instant>,
    last_pos: Option<(i32, i32, u8)>,
    last_move: Option<Instant>,
    stalls: u32,
    sends: u32,
    chose: Vec<String>,
    /// OpNpc: message seq at our last click, and when the inventory last changed (progress)
    send_seq: u64,
    prog: Option<(usize, Instant)>,
    /// Drop: slots sent recently (the inventory update lags a tick)
    dropped: Vec<(usize, Instant)>,
    /// OpNpc: the npc we last clicked and where it stood
    clicked: Option<(u16, i32, i32)>,
    /// Travel: the rendered trip and its timeline
    travel: crate::travel::State,
    /// OpNpc: the box we dismissed (World keeps `chat` until the caller clears it, so it would look open forever)
    chat_cleared: Option<u16>,
    /// TakeObj: how many of the obj we held when it started (one pickup ends the action)
    inv0: Option<u32>,
    /// link metrics: our frame clock when this action started, and whether its first packet was recorded
    start_f: u64,
    handoff_f: Option<u64>,
    first_sent: bool,
    /// Fletch: chat_seq at our last knife use (a menu opened after it is fresh), and count_dialog_seq at the Make X
    /// pick while we wait for "Enter amount"
    fl_chat: u64,
    fl_count: Option<u64>,
}

pub struct Exec {
    pub queue: VecDeque<Action>,
    pub current: Option<Action>,
    st: St,
    pub running: bool, // run toggle with hysteresis on run energy
    pub routes: std::sync::Arc<std::collections::HashMap<String, Route>>,
    pub approach: std::sync::Arc<std::collections::HashMap<(u16, i32, i32), (i32, i32)>>,
    /// frame of the last Done (link metrics: the handoff gap to the next action's start)
    done_f: Option<u64>,
    /// livelock tracking: fingerprint of (position, inventory, xp), when it last changed, and how many actions finished
    /// *after sending packets* since then
    prog_fp: u64,
    prog_at: Option<Instant>,
    dones_np: u32,
    /// the bot's name (travel logs)
    pub name: String,
    /// attack targets the server refused ("Someone else is fighting that."): nid → when, avoided for `SHUN_FOR`
    shunned: Vec<(u16, Instant)>,
    /// Travel profile: minimum travel (the RC army) instead of the danger-averse default
    pub fast: bool,
    /// a terminal status a fast-path tick produced (the session's travel fast path): the next full think's tick
    /// returns it, so the role's failure handling sees it
    pub held: Option<Status>,
    /// travel at walking pace while carrying essence (beat-dispatched ferries: 1 tile a tick on every loaded trip, so the
    /// release beat is the arrival beat; user 2026-11-17 "we should always walk to stay on beat" / "the ferries can run
    /// back": empty, they run, and the loaded walk refills their energy)
    pub walk: bool,
}

const MOVE_RESEND: Duration = Duration::from_secs(4);
/// a patch op's fallback resend (Action::PatchOp): this long since the send and since anything changed (position,
/// inventory, xp: a rake loop adds a weed every 4 ticks), so a live op is never re-clicked
const PATCH_RESEND: Duration = Duration::from_secs(5);
/// slack past an action's own timeout before the wrapper calls it wedged
const DEADLINE_MARGIN_S: u64 = 30;
/// finished actions without progress before `livelock()` reports
pub const LIVELOCK_DONES: u32 = 20;

/// Link metrics (audit step 1): the tick cost of chaining one action into the next, fleet-wide. For each action kind:
/// `handoff` = frames from the previous action's Done to this one's start (planner latency), `gate` = frames from its
/// start to its first packet (the executor's own wait). The server reads a packet sent on frame F in tick F+1, so the
/// ideal link (resource gone → next op read) is handoff 0 + gate 0 + 1. One `LINK` log line per minute.
pub mod links {
    use std::collections::BTreeMap;
    use parking_lot::Mutex;
    use std::time::{Duration, Instant};
    /// a previous Done older than this many frames isn't a chain (the bot idled in between)
    pub const CONTIGUOUS_F: u64 = 10;
    #[derive(Default, Clone)]
    pub struct Agg { pub n: u64, pub handoff: u64, pub gate: u64, /** total = handoff + gate, buckets 0..=15 (15 = 15+) */ pub hist: [u64; 16] }
    static AGG: Mutex<BTreeMap<&'static str, Agg>> = Mutex::new(BTreeMap::new());
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    pub fn record(kind: &'static str, handoff: u64, gate: u64) {
        let mut m = AGG.lock();
        let a = m.entry(kind).or_default();
        a.n += 1; a.handoff += handoff; a.gate += gate; a.hist[((handoff + gate) as usize).min(15)] += 1;
    }
    fn pct(a: &Agg, p: f64) -> usize {
        let want = (a.n as f64 * p).ceil() as u64; let mut c = 0;
        for (i, k) in a.hist.iter().enumerate() { c += k; if c >= want { return i; } }
        15
    }
    /// one line per action kind, e.g. `LINK op_loc: n 812 · handoff 1.02f · gate 2.31f · total p50 3f p90 4f`
    pub fn lines(m: &BTreeMap<&'static str, Agg>) -> Vec<String> {
        m.iter().filter(|(_, a)| a.n > 0).map(|(k, a)| format!("LINK {k}: n {} · handoff {:.2}f · gate {:.2}f · total p50 {}f p90 {}f",
            a.n, a.handoff as f64 / a.n as f64, a.gate as f64 / a.n as f64, pct(a, 0.5), pct(a, 0.9))).collect()
    }
    pub fn snapshot() -> BTreeMap<&'static str, Agg> { AGG.lock().clone() }
    /// every 60 s: log the last minute's links and start a new window
    pub fn maybe_report() {
        let mut last = LAST.lock();
        let due = last.get_or_insert_with(Instant::now).elapsed() >= Duration::from_secs(60);
        if !due { return; }
        *last = Some(Instant::now());
        drop(last);
        let m = std::mem::take(&mut *AGG.lock());
        for l in lines(&m) { eprintln!("[rcarmy] {l}"); }
    }
}

/// how long an npc someone else is fighting stays off our attack list
const SHUN_FOR: Duration = Duration::from_secs(30);
/// every candidate shunned: the oldest shun lapses after this, so the hunter retries instead of waiting out SHUN_FOR
const SHUN_RELAX: Duration = Duration::from_secs(10);

/// Drop the oldest shun if it is at least `SHUN_RELAX` old (shuns only ever leave the list, never stack). True if one went.
pub fn relax_oldest_shun(shunned: &mut Vec<(u16, Instant)>, now: Instant) -> bool {
    let Some(i) = (0..shunned.len()).min_by_key(|&i| shunned[i].1) else { return false };
    if now.duration_since(shunned[i].1) < SHUN_RELAX { return false; }
    shunned.remove(i); true
}
/// face-entity value of a player slot (rs-proto npc.rs: player slot + 32768; 0xffff = none)
const FACE_PLAYER: u16 = 32768;

/// Which npc of `ntype` to attack: one already fighting us (it faces our slot), else the nearest that isn't shunned and
/// doesn't face another player, else the nearest that isn't shunned. None when only shunned ones are left (the caller
/// waits for the shun to lapse or a new npc to spawn).
/// the nearest npc of any type that is fighting us (its face is our player slot), for fighting back
pub fn attacker_of(list: &[rs_proto::npc::Npc], me: (i32, i32), pid: Option<u16>) -> Option<&rs_proto::npc::Npc> {
    let mine = pid.map(|p| p.wrapping_add(FACE_PLAYER))?;
    list.iter().filter(|n| n.face == mine).min_by_key(|n| (n.x - me.0).abs().max((n.z - me.1).abs()))
}

pub fn attack_target<'a>(list: &'a [rs_proto::npc::Npc], ntype: u16, me: (i32, i32), pid: Option<u16>, shunned: &[u16]) -> Option<&'a rs_proto::npc::Npc> {
    let d = |n: &rs_proto::npc::Npc| (n.x - me.0).abs().max((n.z - me.1).abs());
    let mine = pid.map(|p| p.wrapping_add(FACE_PLAYER));
    let of_type = || list.iter().filter(move |n| n.ntype == ntype);
    if let Some(n) = of_type().filter(|n| Some(n.face) == mine).min_by_key(|n| d(n)) { return Some(n); }
    let free = |n: &&rs_proto::npc::Npc| !shunned.contains(&n.nid);
    let fights_other = |n: &&rs_proto::npc::Npc| n.face != 0xffff && n.face >= FACE_PLAYER && Some(n.face) != mine;
    of_type().filter(free).filter(|n| !fights_other(n)).min_by_key(|n| d(n))
        .or_else(|| of_type().filter(free).min_by_key(|n| d(n)))
}

impl Exec {
    pub fn new(routes: std::sync::Arc<std::collections::HashMap<String, Route>>, approach: std::sync::Arc<std::collections::HashMap<(u16, i32, i32), (i32, i32)>>) -> Self {
        Exec { queue: VecDeque::new(), current: None, st: St::default(), running: true, routes, approach, done_f: None, prog_fp: 0, prog_at: None, dones_np: 0, name: String::new(), fast: false, walk: false, held: None, shunned: Vec::new() }
    }
    fn appr(&self, id: u16, x: i32, z: i32) -> (i32, i32) { self.approach.get(&(id, x, z)).copied().unwrap_or((x, z)) }
    pub fn set(&mut self, plan: Vec<Action>) { self.queue = plan.into(); self.current = None; self.st = St::default(); }
    /// (a parked status counts: the session reports it before the planner may set the next plan)
    /// The caller isn't ticking the executor (a random event's stage drives the bot): the current action's clocks stand
    /// still, so it isn't "wedged" or "timed out" for the seconds the event took (swarm-wood Woodcutters: 'op1 loc N' still
    /// current after 49 s, 1263 fails on Eli Mason, 2026-11-26).
    pub fn pause(&mut self) {
        if self.current.is_some() { let n = Instant::now(); self.st.started = Some(n); if self.st.leg_started.is_some() { self.st.leg_started = Some(n); } }
    }
    pub fn busy(&self) -> bool { self.current.is_some() || !self.queue.is_empty() || self.held.is_some() }
    /// why `busy()` holds with nothing current (fleet::stall_note): the parked status and the queue's head
    pub fn stall_debug(&self) -> String {
        format!("held {} queue {} next {:?}", match &self.held { Some(Status::Failed(w)) => format!("Failed({w})"), Some(Status::Done) => "Done".into(), Some(_) => "other".into(), None => "none".into() },
            self.queue.len(), self.queue.front().map(|a| a.label()))
    }
    /// the npc the running action works: an OpNpcId's nid, or the one an OpNpc last clicked (events: never fled from)
    pub fn npc_target(&self) -> Option<u16> {
        match &self.current { Some(Action::OpNpcId { nid, .. }) => Some(*nid), Some(Action::OpNpc { .. }) => self.st.clicked.map(|(n, _, _)| n), _ => None }
    }
    pub fn in_dialog(&self) -> bool { matches!(self.current, Some(Action::Dialog { .. })) }
    /// the npc the running action attacks: an op2 OpNpcId's nid, or the one an op2 OpNpc last clicked (duel::quest_target)
    pub fn attack_nid(&self) -> Option<u16> {
        match &self.current { Some(Action::OpNpcId { op: 2, nid, .. }) => Some(*nid), Some(Action::OpNpc { op: 2, .. }) => self.st.clicked.map(|(n, _, _)| n), _ => None }
    }
    pub fn waiting(&self) -> bool { matches!(self.current, Some(Action::Wait { .. })) }
    /// a Travel is current: its timeline wants a think on every frame (tick-exact sends)
    pub fn traveling(&self) -> bool { matches!(self.current, Some(Action::Travel(_))) }
    pub fn label(&self) -> String { self.current.as_ref().map(|a| a.label()).unwrap_or_else(|| "idle".into()) }
    /// the current action's kind (Action::kind), None when idle
    pub fn kind(&self) -> Option<&'static str> { self.current.as_ref().map(|a| a.kind()) }
    /// how long the current action has run (None when idle): for watchdog lines
    pub fn age(&self) -> Option<Duration> { self.current.as_ref().and(self.st.started).map(|t| t.elapsed()) }
    /// "walk to 1,2 (12 s)" / "idle": what every watchdog line should name
    pub fn describe(&self) -> String { match self.age() { Some(a) => format!("{} ({} s)", self.label(), a.as_secs()), None => "idle".into() } }
    /// Livelock: at least LIVELOCK_DONES actions finished (each after sending packets) with no change in position,
    /// inventory or xp. Returns how long nothing has changed. The supervisor escalates slowly on it (replan, relog,
    /// alert); a bot that is merely idle (a desk waiting for partners) finishes nothing and never trips it.
    pub fn livelock(&self) -> Option<Duration> { (self.dones_np >= LIVELOCK_DONES).then(|| self.prog_at.map(|t| t.elapsed()).unwrap_or_default()) }

    /// The longest an action may stay current, whatever its arm does: its own timeout plus a margin. Past it the
    /// wrapper force-fails it ("wedged"), so no arm bug can leave a bot busy forever.
    fn deadline(&self, a: &Action) -> Duration {
        let s = match a {
            Action::OpLocOnce { timeout, .. } | Action::OpLoc { timeout, .. } | Action::UseOnLoc { timeout, .. } | Action::OpNpc { timeout, .. } | Action::OpNpcId { timeout, .. } | Action::CastOnNpc { timeout, .. } | Action::UseOnNpc { timeout, .. }
            | Action::PatchOp { timeout, .. } | Action::InvButton { timeout, .. }
            | Action::Dialog { timeout, .. } | Action::Wait { timeout, .. } | Action::TakeObj { timeout, .. } | Action::UseOnObj { timeout, .. } | Action::Shop { timeout, .. }
            | Action::Bank { timeout, .. } | Action::BankOps { timeout, .. } | Action::Button { timeout, .. } | Action::Cheat { timeout, .. }
            | Action::UseOnHeld { timeout, .. } | Action::Fletch { timeout, .. } | Action::MakeAtLoc { timeout, .. } | Action::OpHeld { timeout, .. } | Action::Wield { timeout, .. } | Action::Unwield { timeout, .. }
            | Action::Dice { timeout, .. } => *timeout,
            Action::WalkTo(..) => 60,
            Action::WalkNear(..) => 30,
            Action::Drop { .. } => 60,
            Action::AcceptDesign => 10,
            // each leg has its own 120 s limit
            Action::Route(r) => 120 * self.routes.get(r).map(|r| r.steps.len() as u64).unwrap_or(1),
            // twice the trip's predicted time (0.6 s a tick) plus two minutes; travel itself fails a render wait at
            // 30 s and a dead step after slow retries, so this only catches a bug
            Action::Travel(_) => 180 + self.st.travel.predicted() as u64 * 6 / 5,
        };
        Duration::from_secs(s + DEADLINE_MARGIN_S)
    }

    fn fingerprint(w: &World) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        w.pos().hash(&mut h);
        w.inv.slots.hash(&mut h);
        w.stats.values().map(|(xp, _)| *xp as u64).sum::<u64>().hash(&mut h);
        h.finish()
    }

    fn run(&mut self, w: &World) -> bool {
        if w.run_energy < 10 { self.running = false; } else if w.run_energy >= 40 { self.running = true; }
        self.running
    }

    /// Every finished action clears `current`, including arms that `return Status::Done` early: the Drop arm's early
    /// return left a finished drop "current" forever (busy, never re-planned); Runelord ignored trades for 10+ min
    /// after a genie lamp, plus 8 miners and the Falador courier (2026-11-17).
    ///
    /// The wrapper also (audit 2026-11-17, docs/AUDIT-2026-11-17.md): force-fails an action past its deadline, records
    /// link metrics (frames from the previous Done to this action's start, and from its start to its first packet),
    /// and tracks progress for `livelock()`.
    pub fn tick(&mut self, w: &World, out: &mut Out) -> Status {
        if let Some(s) = self.held.take() { return s; }
        let fp = Self::fingerprint(w);
        if fp != self.prog_fp || self.prog_at.is_none() { self.prog_fp = fp; self.prog_at = Some(Instant::now()); self.dones_np = 0; }
        // the executor watchdog: an action current past its deadline is wedged
        if let (Some(a), Some(t)) = (self.current.as_ref(), self.st.started) {
            let (age, dl) = (t.elapsed(), self.deadline(a));
            if age > dl { let l = a.label(); return self.fail(format!("wedged: '{l}' still current after {} s (deadline {} s)", age.as_secs(), dl.as_secs())); }
        }
        let was_idle = self.current.is_none();
        let sent0 = out.buf.len();
        // the lowest-level mountain guard (Tigereye, Ren Onyx, Rex Hematite, Jasper died on White Wolf Mountain, 2026-11-23/24):
        // whoever planned the walk (a Route's first leg from afar, WalkNear, a Travel leg), a fragile bot's click into the box isn't sent
        out.guard = w.pos().filter(|_| crate::routes::guarded(w)).map(|p| (p.0, p.1));
        out.refused = None;
        // a route that just passed a waypoint (or a maze door) goes on to the next step on this same think: one step per
        // think cost a frame at every waypoint and door (a maze is ~40 of them)
        let mut r;
        let mut hops = 0;
        loop {
            let (idx0, len0) = (self.st.idx, out.buf.len());
            r = self.tick_inner(w, out);
            let hop = matches!(self.current, Some(Action::Route(_))) && matches!(r, Status::Running) && out.buf.len() == len0 && self.st.idx > idx0;
            if !hop || hops >= 4 { break; }
            hops += 1;
        }
        out.guard = None;
        if let Some((x, z)) = out.refused.take() {
            return self.fail(format!("walk to {x},{z} crosses White Wolf Mountain and the bot is fragile at {:?}; refused", w.pos()));
        }
        if was_idle && self.current.is_some() {
            // an action started: how long after the previous one finished (only contiguous chains count)
            self.st.start_f = w.frames;
            self.st.handoff_f = self.done_f.filter(|d| w.frames >= *d && w.frames - d <= links::CONTIGUOUS_F).map(|d| w.frames - d);
        }
        if out.buf.len() > sent0 && !self.st.first_sent {
            self.st.first_sent = true;
            if let (Some(a), Some(h)) = (self.current.as_ref(), self.st.handoff_f) { links::record(a.kind(), h, w.frames.saturating_sub(self.st.start_f)); }
        }
        if matches!(r, Status::Done) {
            if self.st.first_sent { self.dones_np = self.dones_np.saturating_add(1); }
            self.current = None;
            self.done_f = Some(w.frames);
        }
        links::maybe_report();
        r
    }

    fn tick_inner(&mut self, w: &World, out: &mut Out) -> Status {
        if self.current.is_none() {
            match self.queue.pop_front() {
                Some(a) => { self.current = Some(a); self.st = St { started: Some(Instant::now()), msg0: w.msg_seq, ..St::default() }; }
                None => return Status::Idle,
            }
        }
        let now = Instant::now();
        let a = self.current.clone().unwrap();
        let elapsed = now.duration_since(self.st.started.unwrap());
        // movement tracking (stall detection)
        if w.pos() != self.st.last_pos { self.st.last_pos = w.pos(); self.st.last_move = Some(now); }
        let still = self.st.last_move.map(|t| now.duration_since(t)).unwrap_or(elapsed);
        let since_send = self.st.last_send.map(|t| now.duration_since(t)).unwrap_or(Duration::MAX);
        let run = self.run(w);
        let r = match &a {
            // inside Aubury's essence mine web walking has no way out (the portal lands where the wizard stands: no fixed transport), so
            // any trip to the outside would fail "no path ... 825 tiles". A bot teleported in mid-flee (mugger, Hal Gabbro / Juno Basalt /
            // Una Feldspar 2026-12-01) or mid-hand-over (Barite, Ned Sunstone) takes the portal first, then the trip runs from the surface.
            Action::Travel(crate::webwalk::render::Goal::Near { x, z, .. }) if w.region() == Region::Mine && !((2870..2960).contains(x) && (4790..4880).contains(z)) => {
                self.queue.push_front(a.clone());
                let p = crate::army::nearest_portal(w);
                self.current = Some(Action::OpLoc { op: 1, id: p.0, x: p.1, z: p.2, until: Cond::NotRegion(Region::Mine), timeout: 40, resend: 4 });
                self.st = St { started: Some(now), msg0: w.msg_seq, ..St::default() };
                return Status::Running;
            }
            Action::Travel(goal) => match crate::travel::tick(&mut self.st.travel, &self.name, goal, w, out, run && !(self.walk && w.inv.count(crate::ids::ESSENCE) > 0), self.fast) {
                // a failed trip ends like any failed action: it stayed current and re-failed "no path" every frame (4/s),
                // so the planner (the quest role's fare check: coins, then the trip again) never ran until the 210 s
                // wedge, and its stale render wait turned the next lookup into an instant "no render after 120 s"
                // (Ora, Zed, Kit Steel to Trufitus with 0 coins after a death, 2026-11-21)
                Status::Failed(f) => { self.current = None; self.queue.clear(); Status::Failed(f) }
                r => r,
            },
            Action::Route(name) => {
                let Some(route) = self.routes.get(name).cloned() else { return self.fail(format!("unknown route {name}")); };
                // a fragile bot never walks a named route over White Wolf Mountain, whoever planned it (Tigereye, Ren Onyx, Rex Hematite
                // died there, 2026-11-23/24: a Genie teleport west, rec_32 east; webwalk's Travel refuses it, the named routes didn't)
                if route.crosses_mountain() && crate::webwalk::graph::Caps::of(w).risk_budget() < 340 {
                    return self.fail(format!("{name}: crosses White Wolf Mountain and the bot is fragile at {:?}; refused", w.pos()));
                }
                if self.st.idx == 0 && self.st.leg_started.is_none() && self.st.sends == 0 && route.exact {
                    // one-way-door mazes: only resume from a waypoint tile we stand on exactly (walls everywhere)
                    if let Some(i) = route.steps.iter().rposition(|st| matches!(st, Step::Walk(x, z) if w.dist(*x, *z) == 0)) { self.st.idx = i; }
                } else if self.st.idx == 0 && self.st.leg_started.is_none() && self.st.sends == 0 {
                    // resume from the closest waypoint (restarts / re-plans mid-route), if we're near the route at all
                    if let Some((i, d)) = route.steps.iter().enumerate()
                        .filter_map(|(i, st)| if let Step::Walk(x, z) = st { Some((i, w.dist(*x, *z))) } else { None })
                        .min_by_key(|(i, d)| (*d, std::cmp::Reverse(*i))) {
                        if d <= 25 && i > 0 {
                            // never skip a door that is still near us (we may be on its far side's approach)
                            let door_before = route.steps[..i].iter().enumerate().rev()
                                .find(|(_, st)| matches!(st, Step::Door { x, z, .. } if w.dist(*x, *z) <= 8)).map(|(j, _)| j);
                            self.st.idx = match door_before { Some(j) => j.saturating_sub(1), None => i };
                        }
                    }
                }
                match route.steps.get(self.st.idx) {
                    None => Status::Done,
                    Some(Step::Walk(x, z)) => {
                        let last = self.st.idx + 1 == route.steps.len();
                        if w.dist(*x, *z) <= if last || route.exact { 0 } else { 2 } {
                            self.st.idx += 1; self.st.leg_started = None; self.st.last_send = None; Status::Running
                        } else {
                            let leg = *self.st.leg_started.get_or_insert(now);
                            if now.duration_since(leg) > Duration::from_secs(120) { return self.fail(format!("{name}: leg {} to {x},{z} timed out at {:?}", self.st.idx, w.pos())); }
                            if since_send >= MOVE_RESEND && (still >= Duration::from_millis(1800) || since_send == Duration::MAX) {
                                // stuck next to a door of this route? it may have been closed again (or our open
                                // never landed): re-open it before re-sending the walk
                                let door = route.steps.iter().filter_map(|s| if let Step::Door { id, x: dx, z: dz } = s { Some((*id, *dx, *dz)) } else { None })
                                    .filter(|(_, dx, dz)| w.dist(*dx, *dz) <= 3).min_by_key(|(_, dx, dz)| w.dist(*dx, *dz));
                                match door {
                                    Some((id, dx, dz)) if still >= Duration::from_secs(6) => { out.op_loc(1, id, dx, dz, false); self.st.stalls += 1; }
                                    _ => out.move_click(*x, *z, run),
                                }
                                self.st.last_send = Some(now);
                            }
                            Status::Running
                        }
                    }
                    Some(Step::Door { id, x, z }) => {
                        if self.st.sends == 0 {
                            out.op_loc(1, *id, *x, *z, false);
                            self.st.sends = 1; self.st.last_send = Some(now);
                            Status::Running
                        } else if since_send >= Duration::from_millis(1800)
                            // an exact route (the maze): its doors teleport us onto the next waypoint with no delay (gen-maze.mts:
                            // own tile → far, far → own; open_and_close_door p_delays only off the door's tile, which those routes
                            // never use), so go on the frame we land there: the flat 1.8 s cost ~1-2 ticks at each of 16-18 doors
                            || (route.exact && matches!(route.steps.get(self.st.idx + 1), Some(Step::Walk(nx, nz)) if w.dist(*nx, *nz) == 0)) {
                            // opened (or was already open: server ignores the op on the open-door id)
                            self.st.idx += 1; self.st.sends = 0; self.st.last_send = None; Status::Running
                        } else { Status::Running }
                    }
                }
            }
            Action::WalkTo(x, z) => {
                if w.dist(*x, *z) <= 0 { Status::Done }
                else if elapsed > Duration::from_secs(60) { return self.fail(format!("walk to {x},{z} timed out at {:?}", w.pos())); }
                else {
                    if since_send >= MOVE_RESEND && (still >= Duration::from_millis(1800) || since_send == Duration::MAX) { out.move_click(*x, *z, run); self.st.last_send = Some(now); }
                    Status::Running
                }
            }
            Action::WalkNear(x, z, d) => {
                if w.dist(*x, *z) <= *d { Status::Done }
                else if elapsed > Duration::from_secs(30) { return self.fail(format!("walk near {x},{z} timed out at {:?}", w.pos())); }
                else {
                    if since_send >= MOVE_RESEND && (still >= Duration::from_millis(1800) || since_send == Duration::MAX) { out.move_click(*x, *z, false); self.st.last_send = Some(now); }
                    Status::Running
                }
            }
            Action::OpLocOnce { op, id, x, z, timeout } => {
                if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("op{op} loc {id} at {x},{z} (once): timed out at {:?}", w.pos())); }
                else if self.st.sends == 0 {
                    if still >= Duration::from_millis(600) {
                        let a = self.appr(*id, *x, *z);
                        out.op_loc_from(*op, *id, *x, *z, a, run);
                        self.st.last_send = Some(now);
                        self.st.sends = 1;
                    }
                    Status::Running
                } else if since_send >= Duration::from_millis(1500) { Status::Done } else { Status::Running }
            }
            Action::OpLoc { op, id, x, z, until, timeout, resend } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { let d = if *id == 2491 || *id == 2492 { format!(" [diag ess {} inv {:?} worn {:?} msgs {:?} since_send {}s]", w.inv.count(1436), w.inv.slots.iter().flatten().map(|(o, _)| *o).collect::<std::collections::BTreeSet<_>>(), w.worn.slots.iter().flatten().map(|(o, _)| *o).collect::<Vec<_>>(), w.recent.iter().rev().take(6).map(|(_, m)| m.chars().take(50).collect::<String>()).collect::<Vec<_>>(), since_send.as_secs()) } else { String::new() }; return self.fail(format!("op{op} loc {id} at {x},{z}: timed out at {:?}{d}", w.pos())); }
                else {
                    if since_send >= Duration::from_secs(*resend) && still >= Duration::from_millis(1200) { let a = self.appr(*id, *x, *z); out.op_loc_from(*op, *id, *x, *z, a, run); self.st.last_send = Some(now); }
                    Status::Running
                }
            }
            Action::UseOnLoc { id, x, z, obj, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("use {obj} on loc {id}: timed out at {:?} (heard {:?})", w.pos(), w.recent.iter().rev().take(3).map(|(_, m)| m.chars().take(60).collect::<String>()).collect::<Vec<_>>())); }
                else {
                    // standing at the loc already (one cook after another): no need to wait out the 1.2 s stillness
                    if since_send >= Duration::from_secs(6) && (still >= Duration::from_millis(1200) || w.dist(*x, *z) <= 1) {
                        match w.inv.first_slot(*obj) {
                            Some(slot) => {
                                // a level-up box (cooking from level 1 throws one every few fish) blocks the use: dismiss
                                // it first, as OpNpc does (the stale-box stall, 2026-11-17)
                                let box_open = w.chat.is_some() && w.chat != self.st.chat_cleared;
                                if box_open || w.main_if.is_some() { out.resume(); out.close_modal(); self.st.chat_cleared = w.chat; }
                                let a = self.appr(*id, *x, *z); out.op_loc_u(*id, *x, *z, a, *obj, slot, run); self.st.last_send = Some(now);
                            }
                            None => return self.fail(format!("use {obj}: not in inventory")),
                        }
                    }
                    Status::Running
                }
            }
            Action::PatchOp { op, obj, base, x, z, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) {
                    let shown = w.loc_changed_shape(*x, *z, 10);
                    let last: Vec<&str> = w.recent.iter().rev().take(3).map(|(_, m)| m.as_str()).collect();
                    return self.fail(format!("patch op{op} {obj:?} on {base} at {x},{z} (shown {shown:?}, {} sends, main {:?}, chat {:?}): timed out at {:?} (last msgs {last:?})", self.st.sends, w.main_if, w.chat, w.pos()));
                }
                else {
                    let first = self.st.sends == 0;
                    let quiet = self.prog_at.is_none_or(|t| t.elapsed() >= PATCH_RESEND);
                    if first || (since_send >= PATCH_RESEND && quiet && still >= Duration::from_millis(1200)) {
                        // patch bases are centrepieces (shape 10); the tile's farmland decor (22) is not the patch
                        let id = w.loc_changed_shape(*x, *z, 10).filter(|id| *id != u16::MAX).unwrap_or(*base);
                        // a level-up box (a new Farming level) blocks the op: dismiss it first, as UseOnLoc does
                        if !first && w.chat.is_some() && w.chat != self.st.chat_cleared { out.resume(); out.close_modal(); self.st.chat_cleared = w.chat; }
                        match obj {
                            Some(o) => match w.inv.first_slot(*o) {
                                Some(slot) => out.op_loc_u(id, *x, *z, (*x, *z), *o, slot, run),
                                None => return self.fail(format!("use {o} on patch {base}: not in inventory")),
                            },
                            None => out.op_loc_from(*op, id, *x, *z, (*x, *z), run),
                        }
                        self.st.sends += 1;
                        self.st.last_send = Some(now);
                    }
                    Status::Running
                }
            }
            Action::InvButton { op, obj, slot, com, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("inv button {op} on {com} slot {slot}: timed out")); }
                else {
                    if since_send >= Duration::from_secs(3) { out.inv_button(*op, *obj, *slot, *com); self.st.last_send = Some(now); }
                    Status::Running
                }
            }
            Action::Button { com, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("button {com}: timed out")); }
                else {
                    if since_send >= Duration::from_secs(3) { out.if_button(*com); self.st.last_send = Some(now); }
                    Status::Running
                }
            }
            Action::UseOnHeld { obj, onto, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("use {obj} on {onto}: timed out")); }
                else {
                    if since_send >= Duration::from_secs(3) {
                        match (w.inv.first_slot(*obj), w.inv.first_slot(*onto)) {
                            (Some(a), Some(b)) => { out.op_held_u(*obj, a, *onto, b); self.st.last_send = Some(now); }
                            _ => return self.fail(format!("use {obj} on {onto}: not both held")),
                        }
                    }
                    Status::Running
                }
            }
            Action::Fletch { knife, log, menu, button, timeout } => {
                let n = w.inv.count(*log);
                if n == 0 { return Status::Done; }
                if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("fletch {log}: timed out with {n} left")); }
                // progress: when the log count last changed
                if self.st.prog.is_none_or(|(c, _)| c != n as usize) { self.st.prog = Some((n as usize, now)); }
                let still = self.st.prog.map(|(_, t)| now.duration_since(t)).unwrap_or_default();
                // "Enter amount" (p_countdialog after Make X): every log we hold
                if let Some(seq) = self.st.fl_count {
                    if w.count_dialog_seq > seq { out.resume_count(n as i32); self.st.fl_count = None; self.st.last_send = Some(now); self.st.prog = Some((n as usize, now)); }
                    else if since_send >= Duration::from_secs(3) { self.st.fl_count = None; } // never asked: the use below starts over
                    return Status::Running;
                }
                // the make-menu, opened since our use: Make X
                if w.chat == Some(*menu) && w.chat_seq > self.st.fl_chat && self.st.last_send.is_some() {
                    out.if_button(*button); self.st.fl_chat = w.chat_seq; self.st.fl_count = Some(w.count_dialog_seq); self.st.last_send = Some(now);
                    return Status::Running;
                }
                // first use, or the batch stalled (a level-up box ends it): the knife on the logs again
                if self.st.last_send.is_none() || (still >= Duration::from_secs(4) && since_send >= Duration::from_secs(4)) {
                    match (w.inv.first_slot(*knife), w.inv.first_slot(*log)) {
                        (Some(a), Some(b)) => {
                            if w.chat.is_some_and(|c| c != *menu) { out.resume(); }
                            out.op_held_u(*knife, a, *log, b); self.st.fl_chat = w.chat_seq; self.st.last_send = Some(now); self.st.prog = Some((n as usize, now));
                        }
                        _ => return self.fail(format!("fletch {log}: no knife")),
                    }
                }
                Status::Running
            }
            Action::MakeAtLoc { id, x, z, item, menu, button, timeout } => {
                let n = w.inv.count(*item);
                if n == 0 { return Status::Done; }
                if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("make from {item} at loc {id}: timed out with {n} left")); }
                if self.st.prog.is_none_or(|(c, _)| c != n as usize) { self.st.prog = Some((n as usize, now)); }
                let still = self.st.prog.map(|(_, t)| now.duration_since(t)).unwrap_or_default();
                if let Some(seq) = self.st.fl_count {
                    if w.count_dialog_seq > seq { out.resume_count(n as i32); self.st.fl_count = None; self.st.last_send = Some(now); self.st.prog = Some((n as usize, now)); }
                    else if since_send >= Duration::from_secs(3) { self.st.fl_count = None; }
                    return Status::Running;
                }
                if w.chat == Some(*menu) && w.chat_seq > self.st.fl_chat && self.st.last_send.is_some() {
                    out.if_button(*button); self.st.fl_chat = w.chat_seq; self.st.fl_count = Some(w.count_dialog_seq); self.st.last_send = Some(now);
                    return Status::Running;
                }
                // first use, or the batch stalled (a level-up box ends it): the soft clay on the wheel again
                if self.st.last_send.is_none() || (still >= Duration::from_secs(4) && since_send >= Duration::from_secs(4)) {
                    match w.inv.first_slot(*item) {
                        Some(slot) => {
                            if w.chat.is_some_and(|c| c != *menu) { out.resume(); }
                            let a = self.appr(*id, *x, *z); out.op_loc_u(*id, *x, *z, a, *item, slot, run);
                            self.st.fl_chat = w.chat_seq; self.st.last_send = Some(now); self.st.prog = Some((n as usize, now));
                        }
                        None => return self.fail(format!("make from {item}: not in inventory")),
                    }
                }
                Status::Running
            }
            Action::OpHeld { obj, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("op1 held {obj}: timed out")); }
                else {
                    if since_send >= Duration::from_secs(3) {
                        match w.inv.first_slot(*obj) {
                            // (a casket's objbox is a paused chat: the item is already ours, the next open resumes it)
                            Some(slot) => { if w.chat.is_some() { out.resume(); } out.op_held1(*obj, slot); self.st.last_send = Some(now); }
                            None => return self.fail(format!("op1 held {obj}: not held")),
                        }
                    }
                    Status::Running
                }
            }
            Action::Wield { obj, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("wield {obj}: timed out")); }
                else {
                    if since_send >= Duration::from_secs(3) {
                        match w.inv.first_slot(*obj) {
                            // an open interface swallows the wield too (Wyn, Zed, Ivo Steel: questjournal 8134 open,
                            // "Wear Silverlight planned 13 times in a row", Demon Slayer stage 3, 2026-11-19): close it first
                            Some(slot) => {
                                if w.main_if.is_some() || w.chat.is_some() { out.close_modal(); }
                                out.wield_slot(*obj, slot); self.st.last_send = Some(now);
                            }
                            None => return self.fail(format!("wield {obj}: not in inventory")),
                        }
                    }
                    Status::Running
                }
            }
            Action::Unwield { obj, until, timeout } => {
                // (still worn: a second copy in the pack already answers `Has(obj)`. 20 Fishers and Diggers stood in their pens
                // for 8+ h after a shift, the plan done at once and the kit never off, 2026-12-12)
                if until.eval(w, self.st.msg0) && w.worn.count(*obj) == 0 { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("unwield {obj}: timed out")); }
                else {
                    if since_send >= Duration::from_secs(3) {
                        match w.worn.slots.iter().position(|s| matches!(s, Some((o, _)) if o == obj)) {
                            // an open interface (Ora Steel: main 2808) can swallow the worn-item op: close it first
                            Some(slot) if w.free_slots() > 0 => {
                                if w.main_if.is_some() || w.chat.is_some() { out.close_modal(); }
                                out.inv_button(1, *obj, slot, crate::ids::COM_WORN); self.st.last_send = Some(now);
                            }
                            Some(_) => return self.fail(format!("unwield {obj}: inventory full")),
                            None => return Status::Done,
                        }
                    }
                    Status::Running
                }
            }
            Action::Cheat { cmd, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("::{cmd}: timed out at {:?}", w.pos())); }
                else {
                    if since_send >= Duration::from_secs(3) { out.cheat(cmd); self.st.last_send = Some(now); }
                    Status::Running
                }
            }
            Action::UseOnNpc { ntype, obj, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("use {obj} on npc {ntype}: timed out (visible npcs {})", w.npcs.list.len())); }
                else {
                    if since_send >= Duration::from_secs(3) && still >= Duration::from_millis(600) {
                        let Some(slot) = w.inv.first_slot(*obj) else { return self.fail(format!("use {obj} on npc {ntype}: not in inventory")); };
                        if let Some(n) = w.npcs.list.iter().filter(|n| n.ntype == *ntype).min_by_key(|n| w.dist(n.x, n.z)) {
                            // an objbox ("You get some wool.") blocks the next use: dismiss it first
                            let box_open = w.chat.is_some() && w.chat != self.st.chat_cleared;
                            if box_open || w.main_if.is_some() { out.resume(); out.close_modal(); self.st.chat_cleared = w.chat; }
                            out.op_npc_u(n.nid, *obj, slot); self.st.last_send = Some(now);
                        }
                    }
                    Status::Running
                }
            }
            Action::OpNpc { op, ntype, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("op{op} npc {ntype}: timed out (visible npcs {})", w.npcs.list.len())); }
                else {
                    // a fishing loop the server is running: don't click again. A re-click mid-loop *ends* it (saltfish.rs2:
                    // op1 with %action_delay neither now nor now+3 falls through without p_opnpc(4)), which cut the
                    // fleet's fishing to ~1k xp/h. Re-click only if it never started or nothing was caught for 30 s.
                    let free = w.free_slots();
                    if self.st.prog.is_none_or(|(f, _)| f != free) { self.st.prog = Some((free, now)); }
                    // the loop ends on its own when the spot moves (fishing spots relocate), on a level-up box or any
                    // other box: click again at once then; otherwise only after 60 s without a catch
                    let spot_same = self.st.clicked.is_some_and(|(nid, x, z)| w.npcs.list.iter().any(|n| n.nid == nid && n.x == x && n.z == z));
                    // a box (level-up, random-event chat) ends the loop; it stays in World after we close it, so
                    // "open" means one we haven't dismissed. 2026-11-17: 13 of 42 fishers stood idle for 10 min
                    // behind a stale level-up box (the click waited for chat.is_none(), which never came).
                    let box_open = w.chat.is_some() && w.chat != self.st.chat_cleared;
                    let looping = self.st.last_send.is_some() && w.msg_since(self.st.send_seq, "You cast out") && spot_same
                        && !w.msg_since(self.st.send_seq, "Congratulations") && !box_open
                        && self.st.prog.is_some_and(|(_, t)| now.duration_since(t) < Duration::from_secs(60));
                    // attacks (op 2) by several bots on one npc type: "Someone else is fighting that." shuns that npc for a
                    // while and re-targets at once; "I'm already under attack!" re-picks at once (attack_target prefers the npc
                    // fighting us). Every hunter used to pick the same nearest rat: Rex and Pip Steel, Witch's Potion, 2026-11-18.
                    let mut resend_now = false;
                    // "I'm already under attack!": something else (any npc type) is fighting us in a single-combat area, so
                    // no hunted npc can be attacked until it's dead. Fight it back first (qimp1, a level-3 hunter at the
                    // imps east of Lumbridge, re-picked imps for 60 s, 2026-11-18)
                    let mut fight_back = false;
                    if *op == 2 && self.st.last_send.is_some() {
                        if w.msg_since(self.st.send_seq, "Someone else is fighting that") || w.msg_since(self.st.send_seq, "I can't reach that") {
                            if let Some((nid, _, _)) = self.st.clicked { self.shunned.push((nid, now)); }
                            self.st.send_seq = w.msg_seq; resend_now = true;
                        } else if w.msg_since(self.st.send_seq, "already under attack") {
                            self.st.send_seq = w.msg_seq; resend_now = true; fight_back = true;
                        }
                    }
                    self.shunned.retain(|(_, t)| now.duration_since(*t) < SHUN_FOR);
                    if (resend_now || (since_send >= Duration::from_secs(5) && still >= Duration::from_millis(1200))) && !looping {
                        let shunned: Vec<u16> = self.shunned.iter().map(|(n, _)| *n).collect();
                        let me = w.pos().map(|p| (p.0, p.1)).unwrap_or_default();
                        let attacker = if fight_back { attacker_of(&w.npcs.list, me, w.pid) } else { None };
                        let mut pick = if *op == 2 { attacker.or_else(|| attack_target(&w.npcs.list, *ntype, me, w.pid, &shunned)) }
                            else { w.npcs.list.iter().filter(|n| n.ntype == *ntype).min_by_key(|n| w.dist(n.x, n.z)) };
                        if pick.is_none() && *op == 2 && relax_oldest_shun(&mut self.shunned, now) {
                            let sh: Vec<u16> = self.shunned.iter().map(|(n, _)| *n).collect();
                            pick = attack_target(&w.npcs.list, *ntype, me, w.pid, &sh);
                        }
                        if let Some(n) = pick {
                            if box_open || w.main_if.is_some() { out.resume(); out.close_modal(); self.st.chat_cleared = w.chat; }
                            self.st.send_seq = w.msg_seq; self.st.clicked = Some((n.nid, n.x, n.z));
                            out.op_npc(*op, n.nid); self.st.last_send = Some(now);
                        }
                    }
                    Status::Running
                }
            }
            Action::OpNpcId { op, nid, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                // another thief found this mark out of reach after we began: end now (the planner deals the next unbarred mark)
                // instead of clicking 8-13 s more for the same "I can't reach that!" (70 Lumbridge Thieves share one mark: 6,000 fails/h, 2026-12-15)
                else if *op == 3 && self.st.started.is_some_and(|t| crate::fleet::barred_since(*nid, t)) { Status::Done }
                // a pickpocket mark we can't walk to ("I can't reach that!" three times): bar it for every job and fail now (Fen Beryl, BankFerry, 2026-11-26: the rc pod's failure path never barred it)
                // (not while stunned: a failed pick stuns, the movecheck cancels our walk to the mark and the engine answers "I can't reach that!" for a mark beside us; five BankFerries barred both Yanille men that way, 2026-11-30)
                else if *op == 3 && w.msg_since(self.st.msg0, "I can't reach that") && !w.msg_since(self.st.msg0, "stunned") && elapsed > Duration::from_secs(6) { crate::fleet::bar_mark(*nid); return self.fail(format!("op{op} npc #{nid}: gone or timed out{}", op3_diag(w, *nid, self.st.msg0, elapsed))); }
                else if elapsed > Duration::from_secs(*timeout) || !w.npcs.list.iter().any(|n| n.nid == *nid) { if *op == 3 && w.npcs.list.iter().any(|n| n.nid == *nid) { crate::fleet::bar_mark(*nid); } return self.fail(format!("op{op} npc #{nid}: gone or timed out{}", if *op == 3 { op3_diag(w, *nid, self.st.msg0, elapsed) } else { String::new() })); }
                else {
                    if since_send >= Duration::from_secs(3) { out.op_npc(*op, *nid); self.st.last_send = Some(now); }
                    Status::Running
                }
            }
            Action::CastOnNpc { spell, nid, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                // the target died (another courier's cast) or walked out of view: done, the planner picks another. Not a
                // failure: 12 in a row relog, and three couriers share 24 chickens and cows
                else if !w.npcs.list.iter().any(|n| n.nid == *nid) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("cast {spell} on npc #{nid}: timed out")); }
                // "You do not have enough ... Runes to cast this spell" (magic.rs2) or a level refusal: no point resending
                else if w.msg_since(self.st.msg0, "to cast this spell") { return self.fail(format!("cast {spell}: refused (runes or level)")); }
                // single combat: someone else's npc, or something else is fighting us. Fail now; the planner re-picks
                // (it prefers the npc facing us)
                else if w.msg_since(self.st.msg0, "Someone else is fighting that") || w.msg_since(self.st.msg0, "already under attack") || w.msg_since(self.st.msg0, "I can't reach that") {
                    return self.fail(format!("cast {spell} on npc #{nid}: taken or unreachable"));
                }
                else {
                    if since_send >= Duration::from_secs(3) {
                        // a level-up box (or any modal) would swallow the cast: clear it first
                        if w.chat.is_some() || w.main_if.is_some() { out.resume(); out.close_modal(); }
                        out.op_npc_t(*nid, *spell); self.st.last_send = Some(now);
                    }
                    Status::Running
                }
            }
            Action::TakeObj { x, z, obj, timeout } => {
                // done when the tile has none left, or when one landed in our inventory: a take picks up one item, and a
                // Digger's dropped ore is a pile of them on one tile. Waiting for the tile to empty re-clicked every 3 s
                // and timed out after a few (smiths: 455 take failures in 20 min, 2026-11-17)
                let have = w.inv.count(*obj);
                let had = *self.st.inv0.get_or_insert(have);
                if have > had || !w.objs.get(&(*x, *z)).is_some_and(|v| v.iter().any(|(o, _)| o == obj)) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("take {obj} at {x},{z}: timed out at {:?}", w.pos())); }
                else {
                    // on or next to the pile already (picking it up one by one): no stillness wait
                    if since_send >= Duration::from_secs(3) && (still >= Duration::from_millis(1200) || w.dist(*x, *z) <= 1) {
                        // on the tile: the op alone; anywhere else the client's move click first (net.rs take_obj_walk)
                        if w.dist(*x, *z) == 0 { out.take_obj(*x, *z, *obj); } else { out.take_obj_walk(*x, *z, *obj, run); }
                        self.st.last_send = Some(now);
                    }
                    Status::Running
                }
            }
            Action::UseOnObj { x, z, obj, use_obj, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("use {use_obj} on obj {obj} at {x},{z}: timed out at {:?}", w.pos())); }
                else {
                    if since_send >= Duration::from_secs(4) && (still >= Duration::from_millis(1200) || w.dist(*x, *z) <= 1) {
                        match w.inv.first_slot(*use_obj) {
                            Some(slot) => { if w.chat.is_some() { out.resume(); } out.op_obj_u(*x, *z, *obj, *use_obj, slot, run); self.st.last_send = Some(now); }
                            None => return self.fail(format!("use {use_obj}: not in inventory")),
                        }
                    }
                    Status::Running
                }
            }
            Action::Dialog { choices, until, timeout } => {
                if until.eval(w, self.st.msg0) && w.chat.is_none() && w.main_if.is_none() { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) {
                    let last: Vec<&str> = w.recent.iter().rev().take(3).map(|(_, m)| m.as_str()).collect();
                    return self.fail(format!("dialogue timed out (chat {:?}, main {:?}, chose {:?}, last msgs {:?})", w.chat, w.main_if, self.st.chose, last));
                }
                else {
                    if since_send >= Duration::from_millis(900) {
                        if let Some(opts) = w.choice_options() {
                            let pick = opts.iter().find(|(_, t)| choices.iter().any(|c| t.to_lowercase().contains(&c.to_lowercase())));
                            if let Some((com, t)) = pick.or_else(|| choices.is_empty().then(|| opts.first()).flatten()) {
                                out.if_button(*com);
                                self.st.chose.push(t.clone());
                                if self.st.chose.len() > 6 { self.st.chose.remove(0); }
                            } else if !choices.is_empty() {
                                let saw: Vec<String> = opts.iter().map(|(_, t)| t.clone()).collect();
                                return self.fail(format!("dialogue options did not match choices {:?}; saw {:?}", choices, saw));
                            }
                        } else if w.chat.is_some() { out.resume(); }
                        else if w.main_if.is_some() { out.close_modal(); }
                        else if until.eval(w, self.st.msg0) { /* waiting for chat to close */ }
                        self.st.last_send = Some(now);
                    }
                    Status::Running
                }
            }
            Action::Drop { keep } => {
                // up to 3 drops per tick (the engine reads 5 user packets a tick: ClientGameProtCategory.USER_EVENT):
                // a full inventory of shrimps took 26 ticks to drop one by one, ~14% of a fisher's hour. The
                // inventory updates a tick later, so a slot already sent isn't sent again for 1.2 s.
                let todo: Vec<(usize, u16)> = w.inv.slots.iter().enumerate()
                    .filter_map(|(i, s)| match s { Some((o, _)) if !keep.contains(o) => Some((i, *o)), _ => None }).collect();
                if todo.is_empty() { return Status::Done; }
                // a message box ("You can't carry any more fish.") blocks inventory ops: dismiss it first
                // once: World keeps chat/main_if until the caller clears them (the server doesn't confirm a close)
                if (w.chat.is_some() || w.main_if.is_some()) && self.st.sends == 0 {
                    out.resume(); out.close_modal(); self.st.sends = 1; self.st.last_send = Some(now);
                    return Status::Running;
                }
                self.st.dropped.retain(|(_, t)| now.duration_since(*t) < Duration::from_millis(1200));
                if since_send >= Duration::from_millis(600) {
                    let next: Vec<(usize, u16)> = todo.iter().filter(|(i, _)| !self.st.dropped.iter().any(|(d, _)| d == i)).take(3).copied().collect();
                    for (slot, obj) in next { out.drop_slot(obj, slot); self.st.dropped.push((slot, now)); }
                    self.st.last_send = Some(now);
                }
                if elapsed > Duration::from_secs(60) { return self.fail("drop timed out".into()); }
                Status::Running
            }
            Action::Dice { bet, after, timeout } => {
                // death_guard_equiproom.rs2: harold_gamble (p_countdialog), harold_roll (death_dice, "Your roll..."), the
                // Roll button com_28 (player_roll), p_pausebutton after "You win!"/"You lose!", then dice_winnings' mes
                const DICE_IF: u16 = 6675;
                const DICE_ROLL: u16 = 8421;
                const DICE_TEXT: u16 = 8426;
                let seen = |m: &str| w.msg_since(self.st.msg0, m);
                if seen("You do not have that much money") || seen("You have to offer some money") {
                    return self.fail(format!("dice: bet {bet} refused"));
                }
                let paid = seen("Harold has given you") || seen("You give Harold his winnings");
                if paid && w.chat.is_none() && w.main_if.is_none() { return Status::Done; }
                if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("dice: timed out (main {:?}, chat {:?})", w.main_if, w.chat)); }
                if since_send >= Duration::from_millis(900) {
                    let text = w.texts.get(&DICE_TEXT).map(String::as_str).unwrap_or("");
                    if self.st.sends & 1 == 0 && w.count_dialog_seq > *after {
                        out.resume_count(*bet as i32); self.st.sends |= 1;
                    } else if w.main_if == Some(DICE_IF) {
                        if text.contains("Your roll") && self.st.sends & 2 == 0 { out.if_button(DICE_ROLL); self.st.sends |= 2; }
                        else if text.contains("win!") || text.contains("lose!") { out.resume(); }
                    } else if w.chat.is_some() { out.resume(); }
                    self.st.last_send = Some(now);
                }
                Status::Running
            }
            Action::Wait { until, timeout } => {
                // waiting is standing still with nothing open: a normal `queue` script (a quest's completion: Waterfall's
                // reward after the chalice) only runs without a modal, and the quest planner's journal re-read kept one
                // open every think (qwf1 live: urn poured, the reward never came, journal reopened forever)
                // except the genie lamp's: EventCtl::housekeeping parks us in a Wait while it picks the skill, and closing the
                // window every frame meant the lamp never got confirmed (6 Miners relog-looped on it, 2026-11-20)
                if w.main_if.is_some() && w.main_if != Some(crate::events::IF_XPLAMP) && w.chat.is_none() { out.close_modal(); }
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail("wait timed out".into()); }
                else { Status::Running }
            }
            Action::Shop { npc, sell, buy, until, timeout } => {
                let open = w.main_if == Some(crate::ids::IF_SHOP);
                if until.eval(w, self.st.msg0) { if open { out.close_modal(); } Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { if open { out.close_modal(); } return self.fail(format!("shop at npc {npc} timed out (open {open})")); }
                // refused for coins: no point clicking on until the timeout (the quest planner fetches coins next)
                else if w.msg_since(self.st.msg0, "You don't have enough coins") { if open { out.close_modal(); } return self.fail(format!("shop at npc {npc}: not enough coins ({} held)", w.inv.count(crate::ids::COINS))); }
                // the shop's other refusals (shop.rs2 buy_item): say so now, not after the timeout (Fen Steel clicked Bob's
                // empty pickaxe slot for 60 s, six times over, 2026-11-18)
                else if w.msg_since(self.st.msg0, "The shop has run out of stock") { if open { out.close_modal(); } return self.fail(format!("shop at npc {npc}: out of stock")); }
                else if w.msg_since(self.st.msg0, "You don't have enough inventory space") { if open { out.close_modal(); } return self.fail(format!("shop at npc {npc}: no inventory space")); }
                else if !open {
                    if since_send >= Duration::from_secs(5) && still >= Duration::from_millis(1200) && w.chat.is_none() {
                        if let Some(n) = w.npcs.list.iter().filter(|n| n.ntype == *npc).min_by_key(|n| w.dist(n.x, n.z)) { out.op_npc(3, n.nid); self.st.last_send = Some(now); }
                    }
                    Status::Running
                } else {
                    if since_send >= Duration::from_millis(800) {
                        if let Some((slot, Some((obj, _)))) = w.inv.slots.iter().enumerate().find(|(_, s)| matches!(s, Some((o, _)) if sell.contains(o))) {
                            out.inv_button(2, *obj, slot, crate::ids::COM_SHOP_SIDE_INV);
                        } else if let Some((obj, sslot)) = buy {
                            // buy 10 / 5 / 1 (shop.rs2 inv_button4/3/2) toward an AtLeast target; 1 otherwise
                            // (also inside an Any: the courier's "a batch, or whatever the shop has left")
                            let target = match until { Cond::AtLeast(o, n) if o == obj => Some(*n),
                                Cond::Any(v) => v.iter().find_map(|c| match c { Cond::AtLeast(o, n) if o == obj => Some(*n), _ => None }), _ => None };
                            let need = target.map_or(1, |n| n.saturating_sub(w.inv.count(*obj)));
                            let op = if need >= 10 { 4 } else if need >= 5 { 3 } else { 2 };
                            out.inv_button(op, *obj, *sslot, crate::ids::COM_SHOP_INV);
                        }
                        self.st.last_send = Some(now);
                    }
                    Status::Running
                }
            }
            Action::Bank { booth, obj, until, timeout } => {
                let open = w.main_if == Some(crate::ids::IF_BANK);
                if until.eval(w, self.st.msg0) { if open { out.close_modal(); } Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { if open { out.close_modal(); } return self.fail(format!("bank: withdraw {obj} timed out (open {open}, bank has {})", w.bank.count(*obj))); }
                else if !open {
                    if since_send >= Duration::from_secs(6) && still >= Duration::from_millis(1200) && w.chat.is_none() {
                        let a = self.appr(booth.0, booth.1, booth.2); out.op_loc_from(2, booth.0, booth.1, booth.2, a, run); self.st.last_send = Some(now);
                    }
                    Status::Running
                } else {
                    // the open bank has none: fails now (FailKind::BankLacks, which no job counts), not after the timeout. A quest looking in an unseen
                    // bank (the pickaxe, Rune Mysteries' items) learns it's empty and re-plans (buys, asks the npc).
                    // last_send only moves on a real click: it used to move every 1.2 s with nothing to click, so the
                    // 1.8 s "has none" check never came and Pip Steel's look for a pickaxe timed out as a FAIL
                    // ("bank: withdraw 1265 timed out (open true, bank has 0)", 2026-11-19)
                    if w.bank_seen && w.bank.count(*obj) == 0 && since_send >= Duration::from_millis(1800) {
                        out.close_modal();
                        return self.fail(format!("bank lacks {obj}"));
                    }
                    if since_send >= Duration::from_millis(1200) {
                        if let Some(slot) = w.bank.first_slot(*obj) {
                            out.inv_button(4, *obj, slot, crate::ids::COM_BANK_INV);
                            self.st.last_send = Some(now);
                        }
                    }
                    Status::Running
                }
            }
            Action::BankOps { booth, ops, timeout } => {
                let open = w.main_if == Some(crate::ids::IF_BANK);
                // (no "loc" in this text: fleet.rs counts "loc … timed out" failures as quiet depleted rocks)
                if elapsed > Duration::from_secs(*timeout) { if open { out.close_modal(); } return self.fail(format!("bank ops at booth {} ({},{}) timed out at op {} of {ops:?} (open {open}, at {:?}); sends {} bank_seen {} bank slots {} used {} free {} · op obj in bank {} slot {:?} inv {}", booth.0, booth.1, booth.2, self.st.idx, w.pos(), self.st.sends, w.bank_seen, w.bank.slots.len(), w.bank.used(), w.free_slots(), match ops.get(self.st.idx) { Some(BankOp::Withdraw { obj, .. }) | Some(BankOp::WithdrawN { obj, .. }) | Some(BankOp::WithdrawOne(obj)) => w.bank.count(*obj), _ => 0 }, match ops.get(self.st.idx) { Some(BankOp::Withdraw { obj, .. }) | Some(BankOp::WithdrawN { obj, .. }) | Some(BankOp::WithdrawOne(obj)) => w.bank.first_slot(*obj), _ => None }, w.inv.slots.iter().flatten().map(|(o, c)| format!("{o}x{c}")).collect::<Vec<_>>().join(","))); }
                if !open {
                    if self.st.idx > 0 { return Status::Done; } // closed after the last op
                    if since_send >= Duration::from_secs(6) && still >= Duration::from_millis(1200) {
                        // a box must not hold the click: a level-up the server queued during a p_delay session (smithing)
                        // only shows once the session ends, on the walk to the bank, and waiting for chat.is_none() timed
                        // the whole trip out (Una Wright, Varrock west, 2026-11-17). Dismiss it in the same flush, as
                        // UseOnLoc does; the server's op handler closes it anyway (clearPendingAction → closeModal).
                        let box_open = w.chat.is_some() && w.chat != self.st.chat_cleared;
                        if box_open || w.main_if.is_some() { out.resume(); out.close_modal(); self.st.chat_cleared = w.chat; }
                        let a = self.appr(booth.0, booth.1, booth.2); out.op_loc_from(2, booth.0, booth.1, booth.2, a, run); self.st.last_send = Some(now);
                    }
                    return Status::Running;
                }
                let tick = since_send >= Duration::from_millis(650);
                match ops.get(self.st.idx) {
                    None => { out.close_modal(); self.current = None; return Status::Done; }
                    Some(BankOp::DepositAll(o)) => {
                        if !w.has(*o) { self.st.idx += 1; self.st.sends = 0; }
                        else if tick { if let Some(slot) = w.inv.first_slot(*o) { out.inv_button(4, *o, slot, crate::ids::COM_BANK_SIDE_INV); self.st.last_send = Some(now); } }
                    }
                    Some(BankOp::WithdrawOne(obj)) => {
                        if w.has(*obj) || w.bank.count(*obj) == 0 || self.st.sends >= 5 { self.st.idx += 1; self.st.sends = 0; }
                        else if tick {
                            if let Some(slot) = w.bank.first_slot(*obj) { out.inv_button(1, *obj, slot, crate::ids::COM_BANK_INV); }
                            self.st.sends += 1; self.st.last_send = Some(now);
                        }
                    }
                    Some(BankOp::WithdrawN { obj, n }) => {
                        if w.inv.count(*obj) >= *n || w.bank.count(*obj) == 0 || w.free_slots() == 0 || self.st.sends >= *n + 4 { self.st.idx += 1; self.st.sends = 0; }
                        else if tick {
                            // the biggest chunk that can't overshoot: withdraw-10 (button 3), -5 (2), -1 (bank.rs2)
                            let left = *n - w.inv.count(*obj);
                            let btn = if left >= 10 { 3 } else if left >= 5 { 2 } else { 1 };
                            if let Some(slot) = w.bank.first_slot(*obj) { out.inv_button(btn, *obj, slot, crate::ids::COM_BANK_INV); }
                            self.st.sends += 1; self.st.last_send = Some(now);
                        }
                    }
                    Some(BankOp::Withdraw { obj, got, noted, min }) => {
                        let done = if *noted { w.has(*got) } else { w.free_slots() == 0 };
                        if done || w.bank.count(*obj) == 0 || (self.st.sends == 0 && w.bank.count(*obj) < *min) { self.st.idx += 1; self.st.sends = 0; }
                        else if tick {
                            // a "withdraw as note" that came out unnoted (the note button lost: sent only on the first
                            // tick, before the bank was ready) fills the pack with raw items and the notes never land:
                            // put them back first (8 Ardougne hub Diggers held 28 raw iron ore for hours, 2026-11-22)
                            if *noted && w.free_slots() == 0 && w.has(*obj) && !w.has(*got) {
                                if let Some(slot) = w.inv.first_slot(*obj) { out.inv_button(4, *obj, slot, crate::ids::COM_BANK_SIDE_INV); }
                            } else if let Some(slot) = w.bank.first_slot(*obj) {
                                // bank_main:com_93 *sets* %bankcert (bank.rs2), so sending it with every withdraw is safe
                                if *noted { out.if_button(crate::ids::COM_BANK_NOTE); }
                                out.inv_button(4, *obj, slot, crate::ids::COM_BANK_INV);
                            }
                            self.st.sends += 1; self.st.last_send = Some(now);
                        }
                    }
                }
                Status::Running
            }
            Action::AcceptDesign => {
                if self.st.sends == 0 { out.if_button(crate::ids::COM_PLAYER_KIT_ACCEPT); self.st.sends = 1; self.st.last_send = Some(now); Status::Running }
                else if since_send >= Duration::from_millis(1500) { Status::Done } else { Status::Running }
            }
        };
        if matches!(r, Status::Done) { self.current = None; }
        let mut r = r;
        if let Status::Failed(f) = &mut r { if f.action.is_none() { f.action = Some(a.clone()); } }
        r
    }

    fn fail(&mut self, why: String) -> Status {
        let a = self.current.take();
        self.queue.clear();
        Status::Failed(Fail::new(why, a))
    }
}

/// Executor harness (audit step 2): a fake World and a real Out, no server. Each test pins one invariant the
/// session loop relies on.
#[cfg(test)]
mod msg_after_tests {
    use super::Cond;
    use crate::world::World;

    // added for mcannon: MsgAfter counts only messages after its own seq, whatever the action's start
    #[test]
    fn msg_after_ignores_messages_up_to_its_seq() {
        let mut w = World::default();
        w.recent.push_back((5, "You replace the railing with no problems.".into()));
        let c = Cond::MsgAfter(5, "no problems");
        assert!(!c.eval(&w, 0), "message 5 was before the step was planned");
        w.recent.push_back((6, "You replace the railing with no problems.".into()));
        assert!(c.eval(&w, 99), "message 6 counts even when the action started after it");
    }
}

#[cfg(test)]
mod attack_tests {
    use super::{attack_target, attacker_of};
    use rs_proto::npc::Npc;
    fn npc(nid: u16, x: i32, face: u16) -> Npc { Npc { nid, ntype: 47, x, z: 0, anim: 0, anim_n: 0, face } }

    #[test]
    fn prefers_the_npc_fighting_us() {
        let l = [npc(1, 1, 0xffff), npc(2, 5, 32768 + 7)];
        assert_eq!(attack_target(&l, 47, (0, 0), Some(7), &[]).map(|n| n.nid), Some(2));
    }
    #[test]
    fn skips_shunned_and_npcs_fighting_others() {
        let l = [npc(1, 1, 32768 + 3), npc(2, 2, 0xffff), npc(3, 3, 0xffff)];
        // 1 fights player 3: the nearest free one is 2
        assert_eq!(attack_target(&l, 47, (0, 0), Some(7), &[]).map(|n| n.nid), Some(2));
        // 2 shunned: 3
        assert_eq!(attack_target(&l, 47, (0, 0), Some(7), &[2]).map(|n| n.nid), Some(3));
        // every free one shunned: the busy one rather than nothing
        assert_eq!(attack_target(&l, 47, (0, 0), Some(7), &[2, 3]).map(|n| n.nid), Some(1));
        // all shunned: none
        assert_eq!(attack_target(&l, 47, (0, 0), Some(7), &[1, 2, 3]).map(|n| n.nid), None);
    }
    #[test]
    fn oldest_shun_lapses_after_10s_and_never_stacks() {
        let t0 = std::time::Instant::now();
        let mut v = vec![(1u16, t0), (2, t0 + std::time::Duration::from_secs(4))];
        assert!(!super::relax_oldest_shun(&mut v, t0 + std::time::Duration::from_secs(9)));
        assert!(super::relax_oldest_shun(&mut v, t0 + std::time::Duration::from_secs(11)));
        assert_eq!(v.iter().map(|x| x.0).collect::<Vec<_>>(), vec![2]);
        assert!(!super::relax_oldest_shun(&mut v, t0 + std::time::Duration::from_secs(11)));
        assert!(!super::relax_oldest_shun(&mut Vec::new(), t0));
    }
    #[test]
    fn fights_back_any_type() {
        // a goblin (type 48) fights us while we hunt imps: it's the one to attack back; none fighting us: nothing
        let mut l = [npc(1, 1, 0xffff), npc(2, 4, 32768 + 7), npc(3, 2, 32768 + 9)];
        l[1].ntype = 48;
        assert_eq!(attacker_of(&l, (0, 0), Some(7)).map(|n| n.nid), Some(2));
        assert!(attacker_of(&l, (0, 0), Some(5)).is_none());
        assert!(attacker_of(&l, (0, 0), None).is_none());
    }
    #[test]
    fn other_types_ignored() {
        let mut l = [npc(1, 1, 0xffff)];
        l[0].ntype = 48;
        assert!(attack_target(&l, 47, (0, 0), None, &[]).is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn exec() -> Exec { Exec::new(Arc::new(Default::default()), Arc::new(Default::default())) }
    fn out() -> Out { Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])) }
    fn world() -> World { let mut w = World::default(); w.me.pos = Some((3200, 3200, 0)); w.inv.slots = vec![None; 28]; w }
    /// a fragile bot is refused any named route whose leg crosses White Wolf Mountain (rec_32: 2745,3402 → 2847,3474 → ...)
    #[test]
    fn fragile_bot_refuses_mountain_route() {
        let mk = |pts: &[(i32, i32)]| Route { level: 0, steps: pts.iter().map(|p| Step::Walk(p.0, p.1)).collect(), target: *pts.last().unwrap(), from: pts[0], exact: false };
        let over = mk(&[(2745, 3402), (2800, 3450), (2900, 3500)]);
        assert!(over.crosses_mountain());
        assert!(!mk(&[(3200, 3200), (3250, 3250)]).crosses_mountain());
        let mut routes = std::collections::HashMap::new();
        routes.insert("rec_32".to_string(), over);
        let mut e = Exec::new(Arc::new(routes), Arc::new(Default::default()));
        let (mut o, mut w) = (out(), world());
        w.me.pos = Some((2745, 3402, 0));
        e.set(vec![Action::Route("rec_32".into())]);
        assert!(matches!(e.tick(&w, &mut o), Status::Failed(f) if f.contains("White Wolf")));
    }

    /// a maze door (exact route) teleports us onto the next waypoint: on the frame we land there the route goes on and the
    /// next walk is clicked in that same think (no flat 1.8 s wait, no frame per passed waypoint)
    #[test]
    fn maze_door_goes_on_the_frame_we_land() {
        let steps = vec![Step::Walk(2903, 4555), Step::Door { id: 3628, x: 2903, z: 4554 }, Step::Walk(2903, 4554), Step::Walk(2890, 4563)];
        let mut routes = std::collections::HashMap::new();
        routes.insert("maze_t".to_string(), Route { level: 0, steps, target: (2890, 4563), from: (2903, 4555), exact: true });
        let mut e = Exec::new(Arc::new(routes), Arc::new(Default::default()));
        let (mut o, mut w) = (out(), world());
        w.me.pos = Some((2903, 4555, 0));
        e.set(vec![Action::Route("maze_t".into())]);
        e.tick(&w, &mut o);
        let mut d = out(); d.op_loc(1, 3628, 2903, 4554, false);
        assert_eq!(o.buf, d.buf, "on the approach tile: the door op, in the same think as the arrival");
        let mut o = out(); e.tick(&w, &mut o);
        assert!(o.buf.is_empty(), "waiting for the door");
        w.me.pos = Some((2903, 4554, 0));
        let mut o = out(); e.tick(&w, &mut o);
        assert!(!o.buf.is_empty(), "landed past the door: the next walk goes out now");
        assert_eq!(e.st.idx, 3);
    }

    /// the click guard: WalkTo / WalkNear from the west across the box send nothing and fail; from inside the box they walk out
    #[test]
    fn fragile_bot_walk_click_into_mountain_refused() {
        let (mut o, mut w) = (out(), world());
        w.me.pos = Some((2787, 3515, 0));
        let mut e = exec();
        e.set(vec![Action::WalkTo(3000, 3480)]);
        let n = o.buf.len();
        assert!(matches!(e.tick(&w, &mut o), Status::Failed(f) if f.contains("White Wolf")));
        assert_eq!(o.buf.len(), n, "no click sent");
        e.set(vec![Action::WalkNear(3000, 3480, 1)]);
        assert!(matches!(e.tick(&w, &mut o), Status::Failed(_)));
        w.me.pos = Some((2847, 3476, 0)); // already inside: walking out is allowed
        e.set(vec![Action::WalkTo(2800, 3490)]);
        assert!(!matches!(e.tick(&w, &mut o), Status::Failed(_)));
        assert!(o.buf.len() > n);
        w.me.pos = Some((2787, 3515, 0)); // west, not crossing
        e.set(vec![Action::WalkTo(2780, 3520)]);
        assert!(!matches!(e.tick(&w, &mut o), Status::Failed(_)));
    }

    fn backdate(e: &mut Exec, secs: u64) { e.st.started = Some(Instant::now() - Duration::from_secs(secs)); }

    /// Fletch: knife on the logs, Make X once the menu opens (a stale `chat` from before doesn't count), the count once
    /// "Enter amount" comes, then silence while the logs go, and Done with none left
    #[test]
    fn fletch_menu_count_then_silence() {
        let (mut e, mut o, mut w) = (exec(), out(), world());
        w.inv.slots[0] = Some((946, 1));
        for i in 1..6 { w.inv.slots[i] = Some((1511, 1)); }
        w.chat = Some(8880); // stale menu from the last load
        e.set(vec![Action::Fletch { knife: 946, log: 1511, menu: 8880, button: 8886, timeout: 150 }]);
        let n0 = o.buf.len();
        assert!(matches!(e.tick(&w, &mut o), Status::Running));
        assert!(o.buf.len() > n0, "the knife use goes out first");
        let n1 = o.buf.len();
        e.tick(&w, &mut o);
        assert_eq!(o.buf.len(), n1, "the stale menu is not clicked");
        w.chat_seq += 1; // the menu opens
        e.tick(&w, &mut o);
        assert!(o.buf.len() > n1, "Make X");
        assert!(e.st.fl_count.is_some());
        let n2 = o.buf.len();
        w.count_dialog_seq += 1; // "Enter amount"
        e.tick(&w, &mut o);
        assert!(o.buf.len() > n2, "the count");
        let n3 = o.buf.len();
        w.inv.slots[1] = None; // fletching
        for _ in 0..5 { assert!(matches!(e.tick(&w, &mut o), Status::Running)); }
        assert_eq!(o.buf.len(), n3, "nothing sent mid-batch: any click clears the weak queue");
        for i in 2..6 { w.inv.slots[i] = None; }
        assert!(matches!(e.tick(&w, &mut o), Status::Done));
    }

    /// The 2026-11-17 outage: Drop with nothing left to drop returned Done early and stayed current forever.
    #[test]
    fn drop_with_nothing_to_drop_finishes_idle() {
        let (mut e, mut o, w) = (exec(), out(), world());
        e.set(vec![Action::Drop { keep: vec![] }]);
        assert!(matches!(e.tick(&w, &mut o), Status::Done));
        assert!(!e.busy(), "a finished action must leave the executor idle");
    }

    #[test]
    fn bank_ops_closed_after_last_op_finishes_idle() {
        let (mut e, mut o, w) = (exec(), out(), world());
        e.set(vec![Action::BankOps { booth: (2213, 3200, 3201), ops: vec![BankOp::DepositAll(1436)], timeout: 30 }]);
        assert!(matches!(e.tick(&w, &mut o), Status::Running));
        e.st.idx = 1; // the ops ran and the bank closed
        assert!(matches!(e.tick(&w, &mut o), Status::Done));
        assert!(!e.busy());
    }

    /// Una Wright, Varrock west, 2026-11-17: a chat box held the booth click for the whole 60 s. The click goes out with
    /// the box open (dismissing it once), and a booth that never opens fails naming itself, without the word "loc"
    /// (fleet.rs counts "loc … timed out" as a quiet depleted rock and never logs it).
    #[test]
    fn bank_ops_click_not_held_by_a_box() {
        let bank = || Action::BankOps { booth: (2213, 3200, 3201), ops: vec![BankOp::DepositAll(1436)], timeout: 30 };
        // the bytes of the booth click alone (no box): tick 1 starts the stillness clock, tick 2 clicks
        let click = { let (mut e, mut o, w) = (exec(), out(), world()); e.set(vec![bank()]); e.tick(&w, &mut o);
                      e.st.last_move = Some(Instant::now() - Duration::from_secs(2)); e.tick(&w, &mut o); o.buf.len() };
        assert!(click > 0);
        let (mut e, mut o, mut w) = (exec(), out(), world());
        w.chat = Some(1); // any open chat box (a level-up)
        e.set(vec![bank()]);
        assert!(matches!(e.tick(&w, &mut o), Status::Running));
        assert!(e.label().contains("booth 2213 (3200,3201)"), "{}", e.label());
        e.st.last_move = Some(Instant::now() - Duration::from_secs(2)); // standing still
        let sent = o.buf.len();
        assert!(matches!(e.tick(&w, &mut o), Status::Running));
        assert!(o.buf.len() - sent > click, "the booth click (not just the dismissal) must go out with a chat box open");
        assert_eq!(e.st.chat_cleared, w.chat, "the box is dismissed with the click");
        backdate(&mut e, 31);
        match e.tick(&w, &mut o) {
            Status::Failed(why) => assert!(why.contains("booth 2213 (3200,3201)") && why.contains("timed out") && !why.contains("loc"), "{why}"),
            _ => panic!("not failed"),
        }
        assert!(!e.busy());
    }

    /// an open bank that holds none of the item fails (FailKind::BankLacks) after 1.8 s since the last send, and closes
    #[test]
    fn bank_withdraw_of_a_missing_item_fails_bank_lacks() {
        let (mut e, mut o, mut w) = (exec(), out(), world());
        w.main_if = Some(crate::ids::IF_BANK);
        w.bank.slots = vec![None; 8];
        e.set(vec![Action::Bank { booth: (2213, 3200, 3201), obj: 995, until: Cond::AtLeast(995, 1), timeout: 60 }]);
        assert!(matches!(e.tick(&w, &mut o), Status::Running), "bank not seen yet");
        w.bank_seen = true;
        e.st.last_send = Some(Instant::now() - Duration::from_millis(1000));
        assert!(matches!(e.tick(&w, &mut o), Status::Running), "under 1.8 s: still looking");
        e.st.last_send = Some(Instant::now() - Duration::from_millis(1900));
        match e.tick(&w, &mut o) {
            Status::Failed(f) => assert_eq!(f.kind, FailKind::BankLacks, "{f}"),
            _ => panic!("not failed"),
        }
        assert!(!e.busy());
    }

    #[test]
    fn done_arms_leave_idle() {
        let (mut o, w) = (out(), world());
        for a in [Action::WalkTo(3200, 3200), Action::WalkNear(3201, 3201, 1), Action::Wait { until: Cond::All(vec![]), timeout: 5 },
                  Action::OpLoc { op: 1, id: 1, x: 3201, z: 3200, until: Cond::Near(3200, 3200, 0), timeout: 5, resend: 3 }] {
            let mut e = exec();
            let k = a.kind();
            e.set(vec![a]);
            assert!(matches!(e.tick(&w, &mut o), Status::Done), "{k}");
            assert!(!e.busy(), "{k}");
        }
    }

    /// Travel: already at the goal → Done and idle; otherwise it renders and runs, or fails (no data), never hangs.
    #[test]
    fn travel_done_or_fails_never_hangs() {
        let (mut o, w) = (out(), world());
        let mut e = exec();
        e.set(vec![Action::Travel(crate::webwalk::render::Goal::near(0, 3200, 3200, 2))]);
        assert!(matches!(e.tick(&w, &mut o), Status::Done), "at the goal");
        assert!(!e.busy());
        assert_eq!(Action::Travel(crate::webwalk::render::Goal::near(0, 1, 1, 0)).kind(), "travel");
        // the deadline covers a trip: 2 minutes before it is rendered
        let mut e = exec();
        e.set(vec![Action::Travel(crate::webwalk::render::Goal::near(0, 3300, 3300, 0))]);
        let a = Action::Travel(crate::webwalk::render::Goal::near(0, 3300, 3300, 0));
        assert!(e.deadline(&a) >= Duration::from_secs(120));
    }

    /// A failed trip ends the action and its queue (like every other failure), so the planner runs next: it stayed
    /// current and re-failed every frame, and the quest role's fare check never ran (Ora, Zed Steel, 2026-11-21)
    #[test]
    fn failed_travel_is_not_current() {
        let (mut o, w) = (out(), world());
        let mut e = exec();
        // a parked status keeps the bot busy until the session reports it (the planner waits for the report)
        e.held = Some(Status::Failed("webwalk: test".into()));
        assert!(e.busy());
        assert!(matches!(e.tick(&w, &mut o), Status::Failed(_)));
        assert!(!e.busy());
        e.set(vec![Action::Travel(crate::webwalk::render::Goal::near(0, 2809, 3086, 1)), Action::WalkTo(3200, 3200)]);
        if crate::webwalk::service::Service::get().is_some() { return; } // map data loaded: no deterministic failure here
        assert!(matches!(e.tick(&w, &mut o), Status::Failed(_)));
        assert!(!e.busy(), "the failed trip and the rest of its plan are gone");
    }

    /// A status parked by the session's travel fast path is returned by the next tick exactly once, then cleared
    /// (a held Failed must count once toward the role's failures).
    #[test]
    fn held_status_returned_once() {
        let (mut o, w) = (out(), world());
        let mut e = exec();
        e.held = Some(Status::Failed("webwalk: test".into()));
        assert!(matches!(e.tick(&w, &mut o), Status::Failed(_)));
        assert!(e.held.is_none());
        assert!(matches!(e.tick(&w, &mut o), Status::Idle), "returned once");
        e.held = Some(Status::Done);
        assert!(matches!(e.tick(&w, &mut o), Status::Done));
        assert!(matches!(e.tick(&w, &mut o), Status::Idle));
    }

    /// A queue runs in order: the second action starts after the first finishes.
    #[test]
    fn queue_advances() {
        let (mut e, mut o, w) = (exec(), out(), world());
        e.set(vec![Action::WalkTo(3200, 3200), Action::Wait { until: Cond::Has(995), timeout: 5 }]);
        assert!(matches!(e.tick(&w, &mut o), Status::Done));
        assert!(e.busy());
        assert!(matches!(e.tick(&w, &mut o), Status::Running));
        assert_eq!(e.label(), "wait");
    }

    /// Every arm's own timeout fails it, clears the queue and leaves the executor idle.
    #[test]
    fn own_timeouts_fail_and_clear() {
        let (mut o, mut w) = (out(), world());
        w.inv.slots[0] = Some((995, 1));
        let never = || Cond::Has(1);
        for a in [Action::Wait { until: never(), timeout: 1 }, Action::OpLoc { op: 1, id: 1, x: 3210, z: 3210, until: never(), timeout: 1, resend: 3 },
                  Action::Dialog { choices: vec![], until: never(), timeout: 1 }, Action::WalkTo(3300, 3300), Action::WalkNear(3300, 3300, 1),
                  Action::TakeObj { x: 3201, z: 3200, obj: 1, timeout: 1 }] {
            let mut e = exec();
            let k = a.kind();
            e.set(vec![a, Action::Wait { until: never(), timeout: 5 }]);
            let first = e.tick(&w, &mut o);
            if matches!(first, Status::Done) { continue; } // (TakeObj with nothing on the tile is done at once)
            backdate(&mut e, 61);
            assert!(matches!(e.tick(&w, &mut o), Status::Failed(_)), "{k} must time out");
            assert!(!e.busy(), "{k}: a failure clears the queue");
        }
    }

    /// The wrapper's deadline catches an action whose arm never ends (whatever bug keeps it running).
    #[test]
    fn wrapper_fails_wedged_action() {
        let (mut e, mut o, mut w) = (exec(), out(), world());
        w.inv.slots[0] = Some((995, 1));
        e.set(vec![Action::Drop { keep: vec![] }]);
        assert!(matches!(e.tick(&w, &mut o), Status::Running));
        backdate(&mut e, 60 + DEADLINE_MARGIN_S + 1);
        match e.tick(&w, &mut o) { Status::Failed(why) => assert!(why.starts_with("wedged"), "{why}"), _ => panic!("not failed") }
        assert!(!e.busy());
    }

    /// Livelock: LIVELOCK_DONES actions that sent packets with nothing changing; any change clears it.
    #[test]
    fn livelock_counts_effective_dones_only() {
        let (mut e, mut o, mut w) = (exec(), out(), world());
        // actions that finish without sending anything (a desk waiting) never count
        for _ in 0..50 { e.set(vec![Action::WalkTo(3200, 3200)]); e.tick(&w, &mut o); }
        assert!(e.livelock().is_none());
        for _ in 0..LIVELOCK_DONES {
            e.set(vec![Action::AcceptDesign]);
            assert!(matches!(e.tick(&w, &mut o), Status::Running)); // sends the button
            e.st.last_send = Some(Instant::now() - Duration::from_secs(2));
            assert!(matches!(e.tick(&w, &mut o), Status::Done));
        }
        assert!(e.livelock().is_some());
        w.me.pos = Some((3201, 3200, 0));
        e.tick(&w, &mut o);
        assert!(e.livelock().is_none(), "progress resets it");
    }

    /// Link metrics: handoff = frames from the previous Done to the next start; gate = start to first packet.
    #[test]
    fn link_metrics_record_handoff_and_gate() {
        let (mut e, mut o, mut w) = (exec(), out(), world());
        w.frames = 10;
        e.set(vec![Action::Wait { until: Cond::All(vec![]), timeout: 5 }]);
        assert!(matches!(e.tick(&w, &mut o), Status::Done));
        w.frames = 12;
        let before = links::snapshot().get("walk_near").cloned().unwrap_or_default();
        e.set(vec![Action::WalkNear(3300, 3300, 1)]); // far away: sends a move at once
        e.tick(&w, &mut o);
        let after = links::snapshot().get("walk_near").cloned().unwrap_or_default();
        assert_eq!(after.n, before.n + 1);
        assert_eq!(after.handoff - before.handoff, 2);
        assert_eq!(after.gate - before.gate, 0);
        // a chain broken by idling (previous Done long ago) isn't a link
        w.frames = 100;
        e.set(vec![Action::WalkNear(3300, 3300, 1)]);
        e.tick(&w, &mut o);
        assert_eq!(links::snapshot().get("walk_near").map(|a| a.n), Some(after.n));
    }

    #[test]
    fn unwield_with_a_second_copy_in_the_pack_still_takes_the_worn_one_off() {
        let mut e = exec();
        let mut w = World::default(); w.me.pos = Some((3267, 3220, 0));
        w.worn.slots = vec![None; 14]; w.worn.slots[7] = Some((1071, 1));
        w.inv.slots = vec![None; 28]; w.inv.slots[0] = Some((1071, 1));
        e.set(vec![Action::Unwield { obj: 1071, until: Cond::Has(1071), timeout: 10 }]);
        let mut out = out();
        assert!(matches!(e.tick(&w, &mut out), Status::Running), "the worn piece is still on");
        assert!(!out.buf.is_empty(), "the worn-item op is sent");
        w.worn.slots[7] = None; w.inv.slots[1] = Some((1071, 1));
        assert!(matches!(e.tick(&w, &mut out), Status::Done));
    }
    #[test]
    fn dialog_with_choices_fails_on_no_match() {
        let (mut e, mut o, mut w) = (exec(), out(), world());
        w.chat = Some(crate::ids::MULTI[0].0);
        for (i, com) in crate::ids::MULTI[0].1.iter().enumerate() {
            w.texts.insert(*com, format!("choice {i}"));
        }
        e.set(vec![Action::Dialog { choices: vec!["nonexistent snippet"], until: Cond::All(vec![]), timeout: 30 }]);
        match e.tick(&w, &mut o) {
            Status::Failed(why) => assert!(why.contains("did not match choices"), "{why}"),
            s => panic!("expected failure, got {:?}", std::mem::discriminant(&s)),
        }
        assert!(!e.busy());
    }
}

/// Why a pickpocket click gave up, for the log: " [24s in_view=true dist=2 attempts=3 fails=0 stunned=0 combat=0 cant_reach=0]".
/// 12,000 "op3 npc #N: gone or timed out" an hour from the Lumbridge Thieves (2026-12-15) could not be told apart as a mark that left view
/// (cheap), 30 s of clicks that never landed, or stun/combat refusals.
pub(crate) fn op3_diag(w: &World, nid: u16, msg0: u64, elapsed: Duration) -> String {
    let n = |s: &str| w.recent.iter().filter(|(q, m)| *q > msg0 && m.contains(s)).count();
    let npc = w.npcs.list.iter().find(|x| x.nid == nid);
    format!(" [{}s in_view={} dist={} attempts={} fails={} stunned={} combat={} cant_reach={}]", elapsed.as_secs(), npc.is_some(),
        npc.map(|x| w.dist(x.x, x.z)).unwrap_or(-1), n("You attempt to pick"), n("You fail to pick"), n("You've been stunned"), n("during combat"), n("I can't reach that"))
}
