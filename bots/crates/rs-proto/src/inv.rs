//! Inventory model from UPDATE_INV_FULL / UPDATE_INV_PARTIAL (server codec/UpdateInv*Encoder.ts).
//! Slot encoding: obj = p2(id + 1) (0 = empty), count = p1, or 255 followed by p4.
use crate::buf::Buf;

/// Component id of the player's backpack (content pack/interface.pack: 3214=inventory:inv).
pub const INVENTORY_COM: u16 = 3214;

#[derive(Default, Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Inv { pub slots: Vec<Option<(u16, u32)>> }

fn read_obj(b: &mut Buf) -> Option<(u16, u32)> {
    let id = b.g2();
    let mut count = b.g1() as u32;
    if count == 255 { count = b.g4() as u32; }
    if id == 0 { None } else { Some((id - 1, count)) }
}

impl Inv {
    /// Returns the component id the packet was for; only applies it if it matches `com`.
    pub fn apply_full(&mut self, body: &[u8], com: u16) -> u16 {
        let mut b = Buf::from(body.to_vec());
        let c = b.g2();
        if c != com { return c; }
        let n = b.g1() as usize;
        self.slots = (0..n).map(|_| read_obj(&mut b)).collect();
        c
    }
    pub fn apply_partial(&mut self, body: &[u8], com: u16) -> u16 {
        let mut b = Buf::from(body.to_vec());
        let c = b.g2();
        if c != com { return c; }
        while b.remaining() >= 4 {
            let slot = b.g1() as usize;
            let obj = read_obj(&mut b);
            if self.slots.len() <= slot { self.slots.resize(slot + 1, None); }
            self.slots[slot] = obj;
        }
        c
    }
    pub fn count(&self, id: u16) -> u32 { self.slots.iter().flatten().filter(|(o, _)| *o == id).map(|(_, c)| c).sum() }
    pub fn first_slot(&self, id: u16) -> Option<usize> { self.slots.iter().position(|s| matches!(s, Some((o, _)) if *o == id)) }
    pub fn used(&self) -> usize { self.slots.iter().flatten().count() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_then_partial() {
        let mut inv = Inv::default();
        // com 3214, 2 slots: bronze_axe(1351) x1, empty
        let mut b = Buf::new(); b.p2(3214).p1(2).p2(1352).p1(1).p2(0).p1(0);
        inv.apply_full(&b.data, INVENTORY_COM);
        assert_eq!(inv.count(1351), 1);
        // partial: slot 1 = logs(1511) x1
        let mut p = Buf::new(); p.p2(3214).p1(1).p2(1512).p1(1);
        inv.apply_partial(&p.data, INVENTORY_COM);
        assert_eq!((inv.count(1511), inv.first_slot(1511), inv.used()), (1, Some(1), 2));
        // big stack
        let mut q = Buf::new(); q.p2(3214).p1(0).p2(996).p1(255).p4(100_000);
        inv.apply_partial(&q.data, INVENTORY_COM);
        assert_eq!(inv.count(995), 100_000);
    }
}
