//! The tick scheduler: a bot's actions laid out on future server ticks.
//!
//! A `Timeline` is a list of events. Each one sends its packets on a frame (`w.frames`: one PLAYER_INFO per server
//! tick; a packet sent on frame F is read in tick F+1), and names the effect that completes it. When it is compiled,
//! every event gets its scheduled frame (`due`): the sum of the predicted ticks before it. At run time an event fires
//! on the frame its predecessor completes, which is exactly `due` when the prediction holds. Events whose effect the
//! bot can't observe (a door opening: we don't model locs) complete blind, on schedule. Lag shifts the rest of the
//! schedule (`lag`), so the ETA stays honest.
//!
//! Fallback (tick-perfect first, slow fallback, docs/memory): an event is retried only once it is clearly dead, past its
//! predicted completion and with no movement for `STALL_F` frames, at most every `RESEND_F` frames, `MAX_RESENDS`
//! times; then the timeline reports `Stuck` and the owner re-plans. A retry never fires on a tick-perfect timer.
use crate::net::Out;
use crate::world::World;

/// what an event sends
#[derive(Clone, Debug)]
pub enum Act {
    /// one move click (the server paths it itself)
    Move { x: i32, z: i32 },
    /// walk to the loc if needed and op it (MOVE_OPCLICK + OPLOCn)
    OpLoc { op: u8, id: u16, x: i32, z: i32 },
    /// use an inventory item on a loc (OPLOCU: a talisman on its ruins)
    UseOnLoc { id: u16, x: i32, z: i32, obj: u16 },
    /// op the nearest npc of this type
    OpNpc { op: u8, ntype: u16 },
    /// one IF_BUTTON (a spell)
    Button(u16),
    /// op a carried item: the first of `objs` in the inventory (jewelry charge stages)
    OpHeld { objs: Vec<u16>, op: u8 },
    /// click through chat: pick the first option containing one of `choices`, else continue
    Dialog { choices: Vec<String> },
}

/// what completes an event
#[derive(Clone, Debug)]
pub enum Until {
    At { level: u8, x: i32, z: i32 },
    Within { level: u8, x: i32, z: i32, r: i32 },
    Level(u8),
    /// unobservable: done this many frames after sending (a door opening)
    Blind(u64),
    ChatOpen,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub act: Act,
    pub until: Until,
    pub ticks: u32,
    pub label: String,
    /// a walk to a door: stalled within 2 tiles of (level, x, z) after a retry means the door is already open (its
    /// open variant can block the tile we were walking to): skip this event and the door op, go straight through
    pub door: Option<(u8, i32, i32)>,
}
impl Event {
    pub fn new(act: Act, until: Until, ticks: u32, label: String) -> Self { Event { act, until, ticks, label, door: None } }
}

#[derive(Debug, PartialEq)]
pub enum TStatus { Running, Done, Stuck(String) }

/// frames without movement past an event's predicted completion before it is retried
const STALL_F: u64 = 4;
const RESEND_F: u64 = 5;
const MAX_RESENDS: u32 = 3;
/// a dialog clicks at most every this many frames (the chat updates a tick after the click)
const DIALOG_F: u64 = 2;
/// Chats a transport loc's op can open instead of moving us, answered by the option to pick, for any trip: the Gnome
/// Stronghold's south gate (CURATED gnomegate-n) opens Femi's boxes chat on a first entry from the south with her near
/// (area_gnome gnome_gate.rs2, femi.rs2 grandtree_femi_boxes): "OK then." sets %femi_help = 2, she forcewalks us off the
/// gate, and the op's retry crosses. A chat whose options match none of these is left alone (the retry's op closes it).
pub const LOC_CHAT_CHOICES: &[&str] = &["OK then."];
/// multi5 (p_choice5_header: the amulet of glory): ids::MULTI covers 2-4 options
const MULTI5: (u16, [u16; 5]) = (2492, [2494, 2495, 2496, 2497, 2498]);

pub struct Timeline {
    pub events: Vec<Event>,
    /// current event
    pub k: usize,
    /// the frame the timeline started on, and each event's scheduled send frame
    pub t0: u64,
    pub due: Vec<u64>,
    /// actual send / completion frames (for the trace and the measured ETA)
    pub sent: Vec<Option<u64>>,
    pub done: Vec<Option<u64>>,
    last_send: u64,
    resends: u32,
    last_pos: Option<(i32, i32, u8)>,
    last_move: u64,
    dialog_at: u64,
    chat_seen: Option<u16>,
}

impl Timeline {
    pub fn new(events: Vec<Event>, now: u64) -> Self {
        let mut due = Vec::with_capacity(events.len());
        let mut t = now;
        for e in &events { due.push(t); t += e.ticks as u64; }
        let n = events.len();
        Timeline { events, k: 0, t0: now, due, sent: vec![None; n], done: vec![None; n], last_send: 0, resends: 0, last_pos: None, last_move: now, dialog_at: 0, chat_seen: None }
    }
    /// predicted frame the whole timeline completes (as compiled)
    pub fn due_end(&self) -> u64 { self.due.last().copied().unwrap_or(self.t0) + self.events.last().map(|e| e.ticks as u64).unwrap_or(0) }
    /// frames behind schedule (negative: ahead), measured at the current event
    pub fn lag(&self, now: u64) -> i64 {
        match (self.k, self.sent.get(self.k).copied().flatten()) {
            (k, Some(s)) if k < self.due.len() => s as i64 - self.due[k] as i64,
            (k, None) if k < self.due.len() => now as i64 - self.due[k] as i64,
            _ => 0,
        }
    }
    /// predicted ticks left, shifted by the current lag
    pub fn eta_left(&self, now: u64) -> u32 { (self.due_end() as i64 + self.lag(now).max(0) - now as i64).max(0) as u32 }
    pub fn label(&self) -> String { self.events.get(self.k).map(|e| e.label.clone()).unwrap_or_else(|| "arrived".into()) }

    fn until(&self, u: &Until, w: &World, sent: u64, now: u64) -> bool {
        let p = w.pos();
        match *u {
            Until::At { level, x, z } => p == Some((x, z, level)),
            Until::Within { level, x, z, r } => p.is_some_and(|(px, pz, l)| l == level && (px - x).abs().max((pz - z).abs()) <= r),
            Until::Level(l) => p.is_some_and(|q| q.2 == l),
            Until::Blind(n) => now >= sent + n,
            Until::ChatOpen => w.chat.is_some() && w.chat != self.chat_seen,
        }
    }

    fn send(&mut self, k: usize, w: &World, out: &mut Out, run: bool, now: u64) {
        match &self.events[k].act {
            Act::Move { x, z } => out.move_click(*x, *z, run),
            Act::OpLoc { op, id, x, z } => { let here = w.pos().map(|p| (p.0, p.1)).unwrap_or((*x, *z)); out.op_loc_from(*op, *id, *x, *z, here, run) }
            Act::UseOnLoc { id, x, z, obj } => {
                let here = w.pos().map(|p| (p.0, p.1)).unwrap_or((*x, *z));
                if let Some(slot) = w.inv.first_slot(*obj) { out.op_loc_u(*id, *x, *z, here, *obj, slot, run); }
            }
            Act::OpNpc { op, ntype } => {
                if let Some(n) = w.npcs.list.iter().filter(|n| n.ntype == *ntype).min_by_key(|n| w.dist(n.x, n.z)) { out.op_npc(*op, n.nid); }
            }
            Act::Button(com) => out.if_button(*com),
            Act::OpHeld { objs, op } => {
                if let Some((slot, obj)) = w.inv.slots.iter().enumerate().find_map(|(i, s)| s.and_then(|(o, _)| objs.contains(&o).then_some((i, o)))) {
                    op_held(out, *op, obj, slot);
                }
            }
            Act::Dialog { .. } => { self.dialog(k, w, out, now); }
        }
        self.last_send = now;
    }

    /// one dialog click: the matching choice, else "click to continue"
    fn dialog(&mut self, k: usize, w: &World, out: &mut Out, now: u64) {
        let Act::Dialog { choices } = &self.events[k].act else { return };
        if now < self.dialog_at + DIALOG_F { return; }
        let opts = w.choice_options().or_else(|| (w.chat == Some(MULTI5.0)).then(|| MULTI5.1.iter().map(|c| (*c, w.texts.get(c).cloned().unwrap_or_default())).collect()));
        if let Some(opts) = opts {
            let pick = opts.iter().find(|(_, t)| choices.iter().any(|c| t.to_lowercase().contains(&c.to_lowercase()))).or(opts.first());
            if let Some((com, _)) = pick { out.if_button(*com); self.dialog_at = now; }
        } else if w.chat.is_some() { out.resume(); self.dialog_at = now; }
    }

    /// a chat open while a loc op is pending (its script talked): click it through, answering LOC_CHAT_CHOICES only.
    /// true: the chat is ours to finish (a continue page or a known choice), so the op's retry waits for it to end (a
    /// resend into Femi's chat cut her script or re-opened the boxes, and three made the gate a failed transport)
    fn loc_chat(&mut self, w: &World, out: &mut Out, now: u64) -> bool {
        if w.chat.is_none() { return false; }
        let pick = match w.choice_options() {
            Some(opts) => match opts.iter().find(|(_, t)| LOC_CHAT_CHOICES.iter().any(|c| t.to_lowercase().contains(&c.to_lowercase()))) {
                Some((com, _)) => Some(*com),
                None => return false,
            },
            None => None,
        };
        if now >= self.dialog_at + DIALOG_F {
            match pick { Some(com) => out.if_button(com), None => out.resume() }
            self.dialog_at = now;
        }
        true
    }

    /// Drive the timeline on a new frame. Fires due events, checks effects, retries dead ones (slowly).
    pub fn on_frame(&mut self, w: &World, out: &mut Out, run: bool) -> TStatus {
        let now = w.frames;
        if w.pos() != self.last_pos { self.last_pos = w.pos(); self.last_move = now; }
        loop {
            let k = self.k;
            if k >= self.events.len() { return TStatus::Done; }
            match self.sent[k] {
                None => {
                    // the first event fires at once; the rest on the frame their predecessor completed (= due when the
                    // prediction holds)
                    self.sent[k] = Some(now);
                    self.resends = 0;
                    if matches!(self.events[k].until, Until::ChatOpen) { self.chat_seen = w.chat; }
                    self.send(k, w, out, run, now);
                    // a blind event of 0 frames, or one already satisfied: complete in this frame
                    if !self.until(&self.events[k].until, w, now, now) { return TStatus::Running; }
                }
                Some(s) => {
                    if !self.until(&self.events[k].until, w, s, now) {
                        if matches!(self.events[k].act, Act::Dialog { .. }) { self.dialog(k, w, out, now); }
                        if matches!(self.events[k].act, Act::OpLoc { .. }) && self.loc_chat(w, out, now) {
                            // the retry's clocks start once the chat (and any forcewalk after it) is over
                            self.last_send = now; self.last_move = now;
                            return TStatus::Running;
                        }
                        // dead? past the predicted completion, not moving, not recently retried
                        let late = now > s + self.events[k].ticks as u64 + 2;
                        if late && now >= self.last_move + STALL_F && now >= self.last_send + RESEND_F {
                            if let (Some((l, x, z)), true) = (self.events[k].door, self.resends >= 1) {
                                if w.pos().is_some_and(|(px, pz, pl)| pl == l && (px - x).abs().max((pz - z).abs()) <= 2) && k + 1 < self.events.len() {
                                    self.done[k] = Some(now);
                                    self.sent[k + 1] = Some(now);
                                    self.done[k + 1] = Some(now);
                                    self.k += 2;
                                    continue;
                                }
                            }
                            if self.resends >= MAX_RESENDS {
                                return TStatus::Stuck(format!("{} (sent f{s}, now f{now}, {} retries, at {:?})", self.events[k].label, self.resends, w.pos()));
                            }
                            self.resends += 1;
                            self.send(k, w, out, run, now);
                        }
                        return TStatus::Running;
                    }
                }
            }
            self.done[k] = Some(now);
            self.k += 1;
        }
    }

    /// predicted vs actual send frame per event, relative to the start: "walk 57 → 3201,3252 0/0 · door … 29/31"
    pub fn trace(&self) -> String {
        self.events.iter().enumerate().map(|(i, e)| format!("{} {}/{}", e.label, self.due[i] - self.t0, self.sent[i].map(|s| (s - self.t0).to_string()).unwrap_or("-".into())))
            .collect::<Vec<_>>().join(" · ")
    }
    /// one line for this frame (TRAVEL_TRACE=1): current event, its schedule, where we are
    pub fn frame_line(&self, w: &World) -> String {
        let k = self.k.min(self.events.len().saturating_sub(1));
        format!("f{:+} pos {:?} ev{} '{}' due {:+} sent {:?} resends {}", w.frames as i64 - self.t0 as i64, w.pos(), self.k, self.events.get(k).map(|e| e.label.as_str()).unwrap_or(""),
            self.due.get(k).map(|d| *d as i64 - self.t0 as i64).unwrap_or(0), self.sent.get(k).copied().flatten().map(|s| s as i64 - self.t0 as i64), self.resends)
    }
}

/// OPHELDn on an inventory slot (obj, slot, the inventory component)
fn op_held(out: &mut Out, op: u8, obj: u16, slot: usize) {
    use rs_proto::prot::{client, client_len};
    let (opcode, len) = match op { 1 => (client::OPHELD1, client_len::OPHELD1), 2 => (client::OPHELD2, client_len::OPHELD2), 3 => (client::OPHELD3, client_len::OPHELD3), 4 => (client::OPHELD4, client_len::OPHELD4), _ => (client::OPHELD5, client_len::OPHELD5) };
    let mut b = Vec::with_capacity(6);
    for v in [obj as u16, slot as u16, crate::ids::COM_INVENTORY] { b.extend_from_slice(&v.to_be_bytes()); }
    out.send(opcode, len, &b);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world_at(x: i32, z: i32, frames: u64) -> World { let mut w = World::default(); w.me.pos = Some((x, z, 0)); w.frames = frames; w }
    fn out() -> Out { Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])) }

    /// events fire on the frame their predecessor completes; with a perfect prediction that is their scheduled frame
    #[test]
    fn fires_on_schedule() {
        let ev = vec![
            Event::new(Act::Move { x: 10, z: 0 }, Until::At { level: 0, x: 10, z: 0 }, 5, "a".into()),
            Event::new(Act::OpLoc { op: 1, id: 1, x: 11, z: 0 }, Until::Blind(1), 1, "door".into()),
            Event::new(Act::Move { x: 20, z: 0 }, Until::At { level: 0, x: 20, z: 0 }, 5, "b".into()),
        ];
        let mut tl = Timeline::new(ev, 100);
        assert_eq!(tl.due, vec![100, 105, 106]);
        let mut o = out();
        assert_eq!(tl.on_frame(&world_at(0, 0, 100), &mut o, true), TStatus::Running);
        assert!(!o.buf.is_empty(), "first click on the first frame");
        for f in 101..105 { let x = ((f - 100) * 2) as i32; assert_eq!(tl.on_frame(&world_at(x, 0, f), &mut o, true), TStatus::Running); }
        // arrives on frame 105: the door op goes out that frame, the next click blind one frame later
        tl.on_frame(&world_at(10, 0, 105), &mut o, true);
        assert_eq!(tl.sent[1], Some(105));
        tl.on_frame(&world_at(10, 0, 106), &mut o, true);
        assert_eq!(tl.sent[2], Some(106));
        assert_eq!(tl.lag(106), 0);
        for f in 107..=111 { let st = tl.on_frame(&world_at(10 + ((f - 106) * 2) as i32, 0, f), &mut o, true); if f == 111 { assert_eq!(st, TStatus::Done); } }
    }

    /// a dead event is retried only after its predicted time and a stall, then the timeline gives up
    #[test]
    fn slow_guarded_retries() {
        let ev = vec![Event::new(Act::Move { x: 10, z: 0 }, Until::At { level: 0, x: 10, z: 0 }, 3, "a".into())];
        let mut tl = Timeline::new(ev, 0);
        let mut o = out();
        let mut sends = vec![];
        let mut status = TStatus::Running;
        for f in 0..60 {
            let before = o.buf.len();
            status = tl.on_frame(&world_at(0, 0, f), &mut o, true);
            if o.buf.len() > before { sends.push(f); }
            if status != TStatus::Running { break; }
        }
        assert_eq!(sends[0], 0);
        assert!(sends[1] >= 6, "a retry before the event was clearly dead: {sends:?}");
        assert!(sends.windows(2).all(|w| w[1] - w[0] >= RESEND_F), "retries too fast: {sends:?}");
        assert!(matches!(status, TStatus::Stuck(_)), "{status:?}");
    }

    /// a loc op whose script talks (Femi at the Stronghold gate): its chat is clicked through for any trip, the known
    /// answer picked, an unknown option left alone
    #[test]
    fn a_talking_loc_op_is_answered() {
        let ev = vec![Event::new(Act::OpLoc { op: 1, id: 190, x: 2459, z: 3383 }, Until::At { level: 0, x: 2461, z: 3385 }, 4, "gate".into())];
        let mut tl = Timeline::new(ev, 0);
        let mut o = out();
        let mut w = world_at(2461, 3382, 0);
        tl.on_frame(&w, &mut o, true);
        // Femi's chatnpc page: click to continue
        w.chat = Some(4882); w.frames = 3;
        let n = o.buf.len();
        tl.on_frame(&w, &mut o, true);
        assert!(o.buf.len() > n, "a continue page is clicked through");
        // her choice: "OK then."
        let (multi, coms) = crate::ids::MULTI[0];
        w.chat = Some(multi); w.frames = 6;
        w.texts.insert(coms[0], "Sorry, I'm a bit busy.".into());
        w.texts.insert(coms[1], "OK then.".into());
        let mut want = out();
        want.if_button(coms[1]);
        let n = o.buf.len();
        tl.on_frame(&w, &mut o, true);
        // (the opcode byte is ISAAC-masked per stream: compare the payload, the button id)
        assert_eq!(o.buf[n + 1..], want.buf[1..], "OK then. is picked");
        // the chat stays open (her lines after the choice) long past the op's 4 ticks: no resend into it
        w.texts.clear(); w.chat = Some(4882);
        let n = o.buf.len();
        for f in 7..30 { w.frames = f; tl.on_frame(&w, &mut o, true); }
        let resumes = o.buf.len() - n;
        let mut one = out(); one.resume();
        assert_eq!(resumes % one.buf.len(), 0, "only continue clicks while her chat is open");
        // the chat over (forcewalked off the gate): after the stall frames, exactly one resend of the op
        w.chat = None;
        let mut sends = vec![];
        for f in 30..36 { w.frames = f; let b = o.buf.len(); tl.on_frame(&w, &mut o, true); if o.buf.len() > b { sends.push(f); } }
        assert_eq!(sends.len(), 1, "one retry after the chat: {sends:?}");
        assert!(sends[0] >= 29 + STALL_F.max(RESEND_F), "not before the stall frames after the chat's last frame (29): {sends:?}");
        // an option none of the answers names: left alone, and the retry closes it
        let (multi, coms) = crate::ids::MULTI[0];
        w.chat = Some(multi);
        w.texts.insert(coms[0], "Pay 1000 coins.".into());
        w.texts.insert(coms[1], "No.".into());
        let mut tl2 = Timeline::new(vec![Event::new(Act::OpLoc { op: 1, id: 190, x: 2459, z: 3383 }, Until::At { level: 0, x: 2461, z: 3385 }, 4, "gate".into())], 100);
        w.frames = 100; tl2.on_frame(&w, &mut o, true);
        w.frames = 103;
        let n = o.buf.len();
        tl2.on_frame(&w, &mut o, true);
        assert_eq!(o.buf.len(), n, "an unknown choice is not clicked");
    }
}
