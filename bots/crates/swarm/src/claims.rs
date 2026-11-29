//! Resource claims for gathering (user, 2026-11-20: "each bot should call a tree so others don't go for it ... shareable
//! for most gathering skills"). A bot claims the resource it is about to work (a tree, a rock: any `Key`), and others
//! skip a resource already claimed by `per` bots. A claim lasts `TTL` and moves with the bot to its next pick, so a bot
//! that logs out, dies or wanders off frees its resource on its own.
//!
//! Before this, a woodcutter walked its site's tree list in order: after each log (normal trees fall on every log) it
//! crossed Draynor Manor onto a stump or a tree three others were chopping. 500-1,400 xp/h per bot, half at 0.
//!
//! The table lives in `Shared` (a hot reload rebuilds it; claims re-form within one pick each).
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// a resource: (loc id, x, z)
pub type Key = (u16, i32, i32);
/// how long a claim holds without being renewed (a normal tree takes a few seconds a log; an oak or willow load ~1 min,
/// and each new click renews it)
/// and a web walk to a far tree (fleet.rs gather_op)
pub const TTL: Duration = Duration::from_secs(120);

/// how long a bot leaves a resource it couldn't reach ("I can't reach that!": a tree walled in by the dead forest)
pub const REFUSED_FOR: Duration = Duration::from_secs(600);

#[derive(Default)]
pub struct Claims { by_bot: HashMap<String, (Key, Instant)>,
    /// (bot, resource) → when the server said it can't reach it: that bot skips it for REFUSED_FOR. Nearest-first picking
    /// kept a bot on its nearest tree, behind a fence, forever (Draynor Manor at 0 xp/h after the claims, 2026-11-20)
    refused: HashMap<(String, Key), Instant>,
    /// resource → who was refused there and when: UNREACH_BOTS bots within UNREACH_FOR make it unreachable for everyone
    /// (one transient refusal, a click mid-walk, the far side of a fence, must not take a loc away from all)
    unreach: HashMap<Key, Vec<(String, Instant)>> }

pub const UNREACH_BOTS: usize = 2;
pub const UNREACH_FOR: Duration = Duration::from_secs(1200);

/// one candidate: the resource, its distance from the bot, and whether it can be worked now (a felled tree or an empty
/// rock can't, but may be claimed to wait for its respawn)
pub struct Cand { pub key: Key, pub dist: i32, pub up: bool }

impl Claims {
    /// bots other than `except` holding a live claim on `key`
    pub fn taken(&self, key: Key, except: &str) -> usize {
        self.by_bot.iter().filter(|(n, (k, t))| *k == key && n.as_str() != except && t.elapsed() < TTL).count()
    }
    pub fn claim(&mut self, who: &str, key: Key) { self.by_bot.insert(who.to_string(), (key, Instant::now())); }
    pub fn release(&mut self, who: &str) { self.by_bot.remove(who); }
    /// `who` can't reach `key`: drop its claim there and leave it to the others. True when this refusal makes `key`
    /// unreachable fleet-wide.
    pub fn refuse(&mut self, who: &str, key: Key) -> bool {
        if self.held(who) == Some(key) { self.release(who); }
        self.refused.insert((who.to_string(), key), Instant::now());
        let was = self.is_unreachable(key);
        let v = self.unreach.entry(key).or_default();
        v.retain(|(n, t)| n != who && t.elapsed() < UNREACH_FOR);
        v.push((who.to_string(), Instant::now()));
        !was && self.is_unreachable(key)
    }
    /// `who` skips `key` for REFUSED_FOR (its own reason: the walk there from where it stands is exposed), without counting
    /// toward the fleet-wide skip: another bot, from elsewhere, may reach it safely
    pub fn shun(&mut self, who: &str, key: Key) {
        if self.held(who) == Some(key) { self.release(who); }
        self.refused.insert((who.to_string(), key), Instant::now());
    }
    fn is_unreachable(&self, key: Key) -> bool {
        self.unreach.get(&key).is_some_and(|v| v.iter().filter(|(_, t)| t.elapsed() < UNREACH_FOR).count() >= UNREACH_BOTS)
    }
    /// the resources skipped fleet-wide now
    pub fn unreachable(&self) -> std::collections::HashSet<Key> { self.unreach.keys().copied().filter(|k| self.is_unreachable(*k)).collect() }
    pub fn refused(&self, who: &str, key: Key) -> bool {
        self.refused.get(&(who.to_string(), key)).is_some_and(|t| t.elapsed() < REFUSED_FOR)
    }
    /// what `who` holds now, if live
    pub fn held(&self, who: &str) -> Option<Key> { self.by_bot.get(who).filter(|(_, t)| t.elapsed() < TTL).map(|(k, _)| *k) }
    pub fn live(&self) -> usize { self.by_bot.values().filter(|(_, t)| t.elapsed() < TTL).count() }

    /// Pick and claim for `who`: the nearest workable resource with room (fewer than `per` other claimants; our own
    /// claim keeps its place, so a bot sticks to its tree while it stands), else the nearest one with room that isn't
    /// workable yet (wait there for the respawn, rather than crowd someone else's). None: every candidate is full; the
    /// caller falls back to its own choice, unclaimed.
    pub fn pick(&mut self, who: &str, cands: &[Cand], per: usize) -> Option<Key> {
        self.by_bot.retain(|_, (_, t)| t.elapsed() < TTL * 4); // forget the long dead
        self.refused.retain(|_, t| t.elapsed() < REFUSED_FOR);
        let ok: Vec<&Cand> = cands.iter().filter(|c| !self.refused(who, c.key)).collect();
        let cands = ok;
        let mut counts: HashMap<Key, usize> = HashMap::new();
        for (n, (k, t)) in &self.by_bot { if n.as_str() != who && t.elapsed() < TTL { *counts.entry(*k).or_default() += 1; } }
        let room = |c: &&&Cand| counts.get(&c.key).copied().unwrap_or(0) < per.max(1);
        let mine = self.held(who);
        // keep ours while it's workable (a willow gives a whole load: don't hop off it after each log)
        let keep = mine.and_then(|k| cands.iter().find(|c| c.key == k && c.up)).map(|c| c.key);
        let best = keep
            .or_else(|| cands.iter().filter(|c| c.up).filter(room).min_by_key(|c| c.dist).map(|c| c.key))
            .or_else(|| cands.iter().filter(room).min_by_key(|c| c.dist).map(|c| c.key))?;
        self.claim(who, best);
        Some(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c(x: i32, dist: i32, up: bool) -> Cand { Cand { key: (1276, x, 0), dist, up } }

    /// one bot per normal tree: the second takes the next nearest; a full set waits on a free stump, never a taken tree
    #[test]
    fn one_per_tree_then_the_next() {
        let mut cl = Claims::default();
        let trees = [c(1, 1, true), c(2, 5, true), c(3, 9, false)];
        assert_eq!(cl.pick("Ada", &trees, 1), Some((1276, 1, 0)));
        assert_eq!(cl.pick("Bo", &trees, 1), Some((1276, 2, 0)), "Ada has the nearest");
        assert_eq!(cl.pick("Cy", &trees, 1), Some((1276, 3, 0)), "both standing trees are taken: wait on the stump");
        assert_eq!(cl.pick("Dee", &trees, 1), None, "all full: the caller's fallback");
        assert_eq!(cl.pick("Ada", &trees, 1), Some((1276, 1, 0)), "a bot keeps its own standing tree");
    }

    /// oaks and willows take two each
    #[test]
    fn two_per_oak() {
        let mut cl = Claims::default();
        let oaks = [c(1, 1, true), c(2, 3, true)];
        assert_eq!(cl.pick("Ada", &oaks, 2), Some((1276, 1, 0)));
        assert_eq!(cl.pick("Bo", &oaks, 2), Some((1276, 1, 0)));
        assert_eq!(cl.pick("Cy", &oaks, 2), Some((1276, 2, 0)));
        assert_eq!(cl.taken((1276, 1, 0), ""), 2);
    }

    /// a tree the bot can't reach is left to the others, for that bot only
    #[test]
    fn refused_for_that_bot() {
        let mut cl = Claims::default();
        let trees = [c(1, 1, true), c(2, 6, true)];
        assert_eq!(cl.pick("Ada", &trees, 1), Some((1276, 1, 0)));
        cl.refuse("Ada", (1276, 1, 0));
        assert_eq!(cl.pick("Ada", &trees, 1), Some((1276, 2, 0)), "the next one, not the fenced nearest again");
        assert_eq!(cl.pick("Bo", &trees, 1), Some((1276, 1, 0)), "Bo may still reach it");
    }

    /// a felled tree is left for a standing one; a released claim frees the tree
    #[test]
    fn felled_and_released() {
        let mut cl = Claims::default();
        assert_eq!(cl.pick("Ada", &[c(1, 1, true)], 1), Some((1276, 1, 0)));
        // Ada's tree fell: she moves to the standing one even though hers is nearer
        assert_eq!(cl.pick("Ada", &[c(1, 1, false), c(2, 4, true)], 1), Some((1276, 2, 0)));
        assert_eq!(cl.taken((1276, 1, 0), "Bo"), 0, "the claim moved with her");
        cl.release("Ada");
        assert_eq!(cl.live(), 0);
    }
}
