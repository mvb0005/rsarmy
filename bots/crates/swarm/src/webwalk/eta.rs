//! Ticks to arrive: the engine's movement and run energy, tick by tick (Player.updateEnergy, PathingEntity).
//! - Running moves 2 steps a tick, walking 1. A run click (ctrl, `tempRun`) runs the whole path while energy ≥ 1%.
//! - Energy (0-10000): a tick with fewer than 2 steps recovers `agility/6 + 8`; a running tick (2 steps) costs
//!   `67 + 67 * min(weight kg, 64) / 64`. No change while delayed.
//! - The bot's run policy is exec.rs `Exec::run`: run from 40 %, walk below 10 % (decided per click).
//! - Doors cost their op tick; transports their script ticks (gen-webwalk.mts `opTicks`, the boats/spells tables).
use super::render::Step;

#[derive(Clone, Copy, Debug)]
pub struct Mover { pub energy: u32, pub agility: u8, pub weight_kg: i32, pub running: bool }

impl Mover {
    pub fn of(w: &crate::world::World, running: bool) -> Mover {
        Mover { energy: w.run_energy as u32 * 100, agility: w.level(16), weight_kg: 0, running }
    }
    fn policy(&mut self) { if self.energy < 1000 { self.running = false; } else if self.energy >= 4000 { self.running = true; } }
    fn rest(&mut self, ticks: u32) { self.energy = (self.energy + ticks * (self.agility as u32 / 6 + 8)).min(10000); }
    /// one click of `tiles` steps: ticks until we stand at its end
    pub fn walk(&mut self, tiles: u32) -> u32 {
        self.policy();
        let run = self.running && self.energy >= 100;
        let (mut left, mut t) = (tiles, 0);
        while left > 0 {
            t += 1;
            let steps = if run && self.energy >= 100 && left >= 2 { 2 } else { 1 };
            left -= steps;
            if steps == 2 { self.energy = self.energy.saturating_sub(67 + (67 * self.weight_kg.clamp(0, 64) / 64) as u32); } else { self.rest(1); }
        }
        t
    }
}

/// Predicted ticks for each step and the total, for a bot starting as `m`
pub fn eta(steps: &[Step], m: &mut Mover) -> (Vec<u32>, u32) {
    let mut per = Vec::with_capacity(steps.len());
    for s in steps {
        let t = match s {
            Step::Walk { tiles, .. } => m.walk(*tiles as u32),
            // the op is read the tick after we arrive, the door opens in it; the next click is read a tick later
            Step::Door { .. } => { m.rest(1); 1 }
            Step::Loc { ticks, .. } | Step::Boat { ticks, .. } | Step::Spell { ticks, .. } | Step::Item { ticks, .. } => { m.rest(*ticks as u32); *ticks as u32 }
        };
        per.push(t);
    }
    let total = per.iter().sum();
    (per, total)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn energy_model() {
        // full energy: 149 running ticks to empty (67 each), i.e. ~268 tiles before the 10 % floor stops the run
        let mut m = Mover { energy: 10000, agility: 1, weight_kg: 0, running: true };
        assert_eq!(m.walk(100), 50);
        assert_eq!(m.energy, 10000 - 50 * 67);
        // empty: walking only (and recovering 8/tick at agility 1)
        let mut m = Mover { energy: 500, agility: 1, weight_kg: 0, running: false };
        assert_eq!(m.walk(10), 10);
        assert_eq!(m.energy, 580);
        // odd tile counts end on a 1-step tick
        let mut m = Mover { energy: 10000, agility: 1, weight_kg: 0, running: true };
        assert_eq!(m.walk(7), 4);
    }
}
