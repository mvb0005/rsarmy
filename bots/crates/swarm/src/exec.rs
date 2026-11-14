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
    Region(Region),
    NotRegion(Region),
    Level(u8),
    Near(i32, i32, i32),
    /// a game message containing this text arrived after the action started
    Msg(&'static str),
    ChatOpen,
    Any(Vec<Cond>),
    All(Vec<Cond>),
}

impl Cond {
    pub fn eval(&self, w: &World, since_msg: u64) -> bool {
        match self {
            Cond::Has(o) => w.has(*o),
            Cond::Lacks(o) => !w.has(*o),
            Cond::InvFull => w.free_slots() == 0,
            Cond::Region(r) => w.region() == *r,
            Cond::NotRegion(r) => w.region() != *r && w.region() != Region::Unknown,
            Cond::Level(l) => w.pos().is_some_and(|p| p.2 == *l),
            Cond::Near(x, z, d) => w.dist(*x, *z) <= *d,
            Cond::Msg(m) => w.msg_since(since_msg, m),
            Cond::ChatOpen => w.chat.is_some(),
            Cond::Any(cs) => cs.iter().any(|c| c.eval(w, since_msg)),
            Cond::All(cs) => cs.iter().all(|c| c.eval(w, since_msg)),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Action {
    Route(String),
    WalkTo(i32, i32),
    OpLoc { op: u8, id: u16, x: i32, z: i32, until: Cond, timeout: u64, resend: u64 },
    UseOnLoc { id: u16, x: i32, z: i32, obj: u16, until: Cond, timeout: u64 },
    OpNpc { op: u8, ntype: u16, until: Cond, timeout: u64 },
    /// click through chat; when a choice box is open pick the first option containing one of `choices`
    Dialog { choices: Vec<&'static str>, until: Cond, timeout: u64 },
    Drop { keep: Vec<u16> },
    Wait { until: Cond, timeout: u64 },
    AcceptDesign,
}

impl Action {
    pub fn label(&self) -> String {
        match self {
            Action::Route(r) => format!("walk {r}"),
            Action::WalkTo(x, z) => format!("walk to {x},{z}"),
            Action::OpLoc { op, id, .. } => format!("op{op} loc {id}"),
            Action::UseOnLoc { id, obj, .. } => format!("use {obj} on loc {id}"),
            Action::OpNpc { op, ntype, .. } => format!("op{op} npc {ntype}"),
            Action::Dialog { .. } => "dialogue".into(),
            Action::Drop { .. } => "drop junk".into(),
            Action::Wait { .. } => "wait".into(),
            Action::AcceptDesign => "accept character design".into(),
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
    pub fn label(&self) -> String { self.current.as_ref().map(|a| a.label()).unwrap_or_else(|| "idle".into()) }

    fn run(&mut self, w: &World) -> bool {
        if w.run_energy < 10 { self.running = false; } else if w.run_energy >= 40 { self.running = true; }
        self.running
    }

    pub fn tick(&mut self, w: &World, out: &mut Out) -> Status {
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
                match route.steps.get(self.st.idx) {
                    None => Status::Done,
                    Some(Step::Walk(x, z)) => {
                        let last = self.st.idx + 1 == route.steps.len();
                        if w.dist(*x, *z) <= if last { 0 } else { 2 } {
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
                    if since_send >= Duration::from_secs(6) && still >= Duration::from_millis(1200) {
                        match w.inv.first_slot(*obj) {
                            Some(slot) => { let a = self.appr(*id, *x, *z); out.op_loc_u(*id, *x, *z, a, *obj, slot, run); self.st.last_send = Some(now); }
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
                    if since_send >= Duration::from_secs(5) && still >= Duration::from_millis(1200) && w.chat.is_none() {
                        if let Some(n) = w.npcs.list.iter().filter(|n| n.ntype == *ntype).min_by_key(|n| w.dist(n.x, n.z)) {
                            out.op_npc(*op, n.nid); self.st.last_send = Some(now);
                        }
                    }
                    Status::Running
                }
            }
            Action::Dialog { choices, until, timeout } => {
                if until.eval(w, self.st.msg0) && w.chat.is_none() && w.main_if.is_none() { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail(format!("dialogue timed out (chat {:?})", w.chat)); }
                else {
                    if since_send >= Duration::from_millis(900) {
                        if let Some(opts) = w.choice_options() {
                            let pick = opts.iter().find(|(_, t)| choices.iter().any(|c| t.to_lowercase().contains(&c.to_lowercase()))).or(opts.first());
                            if let Some((com, _)) = pick { out.if_button(*com); }
                        } else if w.chat.is_some() { out.resume(); }
                        else if w.main_if.is_some() { out.close_modal(); }
                        else if until.eval(w, self.st.msg0) { /* waiting for chat to close */ }
                        self.st.last_send = Some(now);
                    }
                    Status::Running
                }
            }
            Action::Drop { keep } => {
                match w.inv.slots.iter().enumerate().find(|(_, s)| matches!(s, Some((o, _)) if !keep.contains(o))) {
                    None => Status::Done,
                    Some((slot, Some((obj, _)))) => {
                        if since_send >= Duration::from_millis(650) { out.drop_slot(*obj, slot); self.st.last_send = Some(now); }
                        if elapsed > Duration::from_secs(60) { return self.fail("drop timed out".into()); }
                        Status::Running
                    }
                    _ => Status::Done,
                }
            }
            Action::Wait { until, timeout } => {
                if until.eval(w, self.st.msg0) { Status::Done }
                else if elapsed > Duration::from_secs(*timeout) { return self.fail("wait timed out".into()); }
                else { Status::Running }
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
