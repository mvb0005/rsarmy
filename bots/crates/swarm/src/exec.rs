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
    Lacks(u16),
    InvFull,
    /// at most n free inventory slots
    FreeAtMost(usize),
    Region(Region),
    NotRegion(Region),
    Level(u8),
    /// no longer on this floor: another level, or crossed between underground (z ≥ 6400) and the surface
    LeftFloor(u8, bool),
    Near(i32, i32, i32),
    /// a game message containing this text arrived after the action started
    Msg(&'static str),
    ChatOpen,
    /// fewer than n of this obj in the inventory (one cook, one craft: the item was used up)
    CountBelow(u16, u32),
    Any(Vec<Cond>),
    All(Vec<Cond>),
}

impl Cond {
    pub fn eval(&self, w: &World, since_msg: u64) -> bool {
        match self {
            Cond::Has(o) => w.has(*o),
            Cond::Lacks(o) => !w.has(*o),
            Cond::InvFull => w.free_slots() == 0,
            Cond::FreeAtMost(n) => w.free_slots() <= *n,
            Cond::Region(r) => w.region() == *r,
            Cond::NotRegion(r) => w.region() != *r && w.region() != Region::Unknown,
            Cond::Level(l) => w.pos().is_some_and(|p| p.2 == *l),
            Cond::LeftFloor(l, ug) => w.pos().is_some_and(|p| p.2 != *l || (p.1 >= 6400) != *ug),
            Cond::Near(x, z, d) => w.dist(*x, *z) <= *d,
            Cond::Msg(m) => w.msg_since(since_msg, m),
            Cond::ChatOpen => w.chat.is_some(),
            Cond::CountBelow(o, n) => w.inv.count(*o) < *n,
            Cond::Any(cs) => cs.iter().any(|c| c.eval(w, since_msg)),
            Cond::All(cs) => cs.iter().all(|c| c.eval(w, since_msg)),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Action {
    Route(String),
    WalkTo(i32, i32),
    /// walk until within `d` tiles (tile may be occupied / unreachable exactly)
    WalkNear(i32, i32, i32),
    OpLoc { op: u8, id: u16, x: i32, z: i32, until: Cond, timeout: u64, resend: u64 },
    UseOnLoc { id: u16, x: i32, z: i32, obj: u16, until: Cond, timeout: u64 },
    OpNpc { op: u8, ntype: u16, until: Cond, timeout: u64 },
    /// op a specific npc (by index): random-event npcs that call *our* name
    OpNpcId { op: u8, nid: u16, until: Cond, timeout: u64 },
    /// click through chat; when a choice box is open pick the first option containing one of `choices`
    Dialog { choices: Vec<&'static str>, until: Cond, timeout: u64 },
    Drop { keep: Vec<u16> },
    Wait { until: Cond, timeout: u64 },
    /// take a ground stack of `obj` at (x, z) (OPOBJ3); done when it's gone from that tile
    TakeObj { x: i32, z: i32, obj: u16, timeout: u64 },
    AcceptDesign,
    /// open a shop (OPNPC3), sell every item in `sell` one at a time, then buy `buy` (obj, shop slot) until `until`
    Shop { npc: u16, sell: Vec<u16>, buy: Option<(u16, usize)>, until: Cond, timeout: u64 },
    /// open the bank at a booth (op2) and withdraw all of `obj`
    Bank { booth: (u16, i32, i32), obj: u16, until: Cond, timeout: u64 },
    /// open the bank at a booth (op2), run `ops` in order (one per tick), close it
    BankOps { booth: (u16, i32, i32), ops: Vec<BankOp>, timeout: u64 },
}

#[derive(Debug, Clone)]
pub enum BankOp {
    /// deposit every `obj` we carry (bank_side:inv INV_BUTTON4; certs are un-noted on deposit)
    DepositAll(u16),
    /// withdraw all of `obj`, as notes if `noted` (bank_main:com_93 sets %bankcert; it resets on every open);
    /// done once `got` (the obj that lands in the inventory) is held, or the bank has none
    /// (unnoted: done when the inventory is full or the bank ran out). Skipped when the bank holds fewer than `min`.
    Withdraw { obj: u16, got: u16, noted: bool, min: u32 },
    /// withdraw exactly one `obj` (bank_main:inv INV_BUTTON1); skipped once held or when the bank has none
    WithdrawOne(u16),
}

impl Action {
    pub fn label(&self) -> String {
        match self {
            Action::Route(r) => format!("walk {r}"),
            Action::WalkTo(x, z) => format!("walk to {x},{z}"),
            Action::WalkNear(x, z, d) => format!("walk near {x},{z} (≤{d})"),
            Action::OpLoc { op, id, .. } => format!("op{op} loc {id}"),
            Action::UseOnLoc { id, obj, .. } => format!("use {obj} on loc {id}"),
            Action::OpNpc { op, ntype, .. } => format!("op{op} npc {ntype}"),
            Action::OpNpcId { op, nid, .. } => format!("event: op{op} npc #{nid}"),
            Action::TakeObj { x, z, obj, .. } => format!("take {obj} at {x},{z}"),
            Action::Dialog { .. } => "dialogue".into(),
            Action::Drop { .. } => "drop junk".into(),
            Action::Wait { .. } => "wait".into(),
            Action::AcceptDesign => "accept character design".into(),
            Action::Shop { npc, .. } => format!("shop at npc {npc}"),
            Action::Bank { obj, .. } => format!("bank: withdraw {obj}"),
            Action::BankOps { ops, .. } => format!("bank: {ops:?}"),
        }
    }
}

pub enum Status { Idle, Running, Done, Failed(String) }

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
    /// OpNpc: the box we dismissed (World keeps `chat` until the caller clears it, so it would look open forever)
    chat_cleared: Option<u16>,
}

pub struct Exec {
    pub queue: VecDeque<Action>,
    pub current: Option<Action>,
    st: St,
    pub running: bool, // run toggle with hysteresis on run energy
    pub routes: std::sync::Arc<std::collections::HashMap<String, Route>>,
    pub approach: std::sync::Arc<std::collections::HashMap<(u16, i32, i32), (i32, i32)>>,
}

const MOVE_RESEND: Duration = Duration::from_secs(4);

impl Exec {
    pub fn new(routes: std::sync::Arc<std::collections::HashMap<String, Route>>, approach: std::sync::Arc<std::collections::HashMap<(u16, i32, i32), (i32, i32)>>) -> Self {
        Exec { queue: VecDeque::new(), current: None, st: St::default(), running: true, routes, approach }
    }
    fn appr(&self, id: u16, x: i32, z: i32) -> (i32, i32) { self.approach.get(&(id, x, z)).copied().unwrap_or((x, z)) }
    pub fn set(&mut self, plan: Vec<Action>) { self.queue = plan.into(); self.current = None; self.st = St::default(); }
    pub fn busy(&self) -> bool { self.current.is_some() || !self.queue.is_empty() }
    pub fn in_dialog(&self) -> bool { matches!(self.current, Some(Action::Dialog { .. })) }
    pub fn label(&self) -> String { self.current.as_ref().map(|a| a.label()).unwrap_or_else(|| "idle".into()) }

    fn run(&mut self, w: &World) -> bool {
        if w.run_energy < 10 { self.running = false; } else if w.run_energy >= 40 { self.running = true; }
        self.running
    }

    /// Every finished action clears `current`, including arms that `return Status::Done` early: the Drop arm's early
    /// return left a finished drop "current" forever (busy, never re-planned); Runelord ignored trades for 10+ min
    /// after a genie lamp, plus 8 miners and the Falador courier (2026-11-17).
    pub fn tick(&mut self, w: &World, out: &mut Out) -> Status {
        let r = self.tick_inner(w, out);
        if matches!(r, Status::Done) { self.current = None; }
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
            Action::Route(name) => {
                let Some(route) = self.routes.get(name).cloned() else { return self.fail(format!("unknown route {name}")); };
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
                        } else if since_send >= Duration::from_millis(1800) {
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
            Action::OpLoc { op, id, x, z, until, timeout, resend } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("op{op} loc {id} at {x},{z}: timed out at {:?}", w.pos())); }
                else {
                    if since_send >= Duration::from_secs(*resend) && still >= Duration::from_millis(1200) { let a = self.appr(*id, *x, *z); out.op_loc_from(*op, *id, *x, *z, a, run); self.st.last_send = Some(now); }
                    Status::Running
                }
            }
            Action::UseOnLoc { id, x, z, obj, until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("use {obj} on loc {id}: timed out at {:?}", w.pos())); }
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
                    if since_send >= Duration::from_secs(5) && still >= Duration::from_millis(1200) && !looping {
                        if let Some(n) = w.npcs.list.iter().filter(|n| n.ntype == *ntype).min_by_key(|n| w.dist(n.x, n.z)) {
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
                else if elapsed > Duration::from_secs(*timeout) || !w.npcs.list.iter().any(|n| n.nid == *nid) { return self.fail(format!("op{op} npc #{nid}: gone or timed out")); }
                else {
                    if since_send >= Duration::from_secs(3) { out.op_npc(*op, *nid); self.st.last_send = Some(now); }
                    Status::Running
                }
            }
            Action::TakeObj { x, z, obj, timeout } => {
                if !w.objs.get(&(*x, *z)).is_some_and(|v| v.iter().any(|(o, _)| o == obj)) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("take {obj} at {x},{z}: timed out at {:?}", w.pos())); }
                else {
                    if since_send >= Duration::from_secs(3) && still >= Duration::from_millis(1200) { out.take_obj(*x, *z, *obj); self.st.last_send = Some(now); }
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
                            let pick = opts.iter().find(|(_, t)| choices.iter().any(|c| t.to_lowercase().contains(&c.to_lowercase()))).or(opts.first());
                            if let Some((com, t)) = pick { out.if_button(*com); self.st.chose.push(t.clone()); if self.st.chose.len() > 6 { self.st.chose.remove(0); } }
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
            Action::Wait { until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail("wait timed out".into()); }
                else { Status::Running }
            }
            Action::Shop { npc, sell, buy, until, timeout } => {
                let open = w.main_if == Some(crate::ids::IF_SHOP);
                if until.eval(w, self.st.msg0) { if open { out.close_modal(); } Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { if open { out.close_modal(); } return self.fail(format!("shop at npc {npc} timed out (open {open})")); }
                else if !open {
                    if since_send >= Duration::from_secs(5) && still >= Duration::from_millis(1200) && w.chat.is_none() {
                        if let Some(n) = w.npcs.list.iter().filter(|n| n.ntype == *npc).min_by_key(|n| w.dist(n.x, n.z)) { out.op_npc(3, n.nid); self.st.last_send = Some(now); }
                    }
                    Status::Running
                } else {
                    if since_send >= Duration::from_millis(800) {
                        if let Some((slot, Some((obj, _)))) = w.inv.slots.iter().enumerate().find(|(_, s)| matches!(s, Some((o, _)) if sell.contains(o))) {
                            out.inv_button(2, *obj, slot, crate::ids::COM_SHOP_SIDE_INV);
                        } else if let Some((obj, sslot)) = buy { out.inv_button(2, *obj, *sslot, crate::ids::COM_SHOP_INV); }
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
                    if since_send >= Duration::from_millis(1200) {
                        if let Some(slot) = w.bank.first_slot(*obj) { out.inv_button(4, *obj, slot, crate::ids::COM_BANK_INV); }
                        self.st.last_send = Some(now);
                    }
                    Status::Running
                }
            }
            Action::BankOps { booth, ops, timeout } => {
                let open = w.main_if == Some(crate::ids::IF_BANK);
                if elapsed > Duration::from_secs(*timeout) { if open { out.close_modal(); } return self.fail(format!("bank ops timed out at op {} of {ops:?} (open {open})", self.st.idx)); }
                if !open {
                    if self.st.idx > 0 { return Status::Done; } // closed after the last op
                    if since_send >= Duration::from_secs(6) && still >= Duration::from_millis(1200) && w.chat.is_none() {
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
                    Some(BankOp::Withdraw { obj, got, noted, min }) => {
                        let done = if *noted { w.has(*got) } else { w.free_slots() == 0 };
                        if done || w.bank.count(*obj) == 0 || (self.st.sends == 0 && w.bank.count(*obj) < *min) { self.st.idx += 1; self.st.sends = 0; }
                        else if tick {
                            if *noted && self.st.sends == 0 { out.if_button(crate::ids::COM_BANK_NOTE); }
                            else if let Some(slot) = w.bank.first_slot(*obj) { out.inv_button(4, *obj, slot, crate::ids::COM_BANK_INV); }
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
        r
    }

    fn fail(&mut self, why: String) -> Status {
        self.current = None;
        self.queue.clear();
        Status::Failed(why)
    }
}
