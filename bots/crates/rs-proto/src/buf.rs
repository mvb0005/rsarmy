//! Byte buffer with the engine's Packet.ts conventions (big-endian; strings are Latin-1 terminated by 10 '\n').

#[derive(Default, Clone)]
pub struct Buf {
    pub data: Vec<u8>,
    pub pos: usize,
}

impl Buf {
    pub fn new() -> Self { Buf { data: Vec::with_capacity(64), pos: 0 } }
    pub fn from(data: Vec<u8>) -> Self { Buf { data, pos: 0 } }

    // ---- writes (append)
    pub fn p1(&mut self, v: i32) -> &mut Self { self.data.push(v as u8); self }
    pub fn p2(&mut self, v: i32) -> &mut Self { self.data.extend_from_slice(&(v as u16).to_be_bytes()); self }
    pub fn p4(&mut self, v: i32) -> &mut Self { self.data.extend_from_slice(&v.to_be_bytes()); self }
    pub fn pdata(&mut self, d: &[u8]) -> &mut Self { self.data.extend_from_slice(d); self }
    pub fn pjstr(&mut self, s: &str) -> &mut Self {
        self.data.extend(s.chars().map(|c| c as u32 as u8));
        self.data.push(10);
        self
    }

    // ---- reads (from pos)
    pub fn remaining(&self) -> usize { self.data.len().saturating_sub(self.pos) }
    pub fn g1(&mut self) -> u8 { let v = self.data[self.pos]; self.pos += 1; v }
    pub fn g1s(&mut self) -> i8 { self.g1() as i8 }
    pub fn g2(&mut self) -> u16 { let v = u16::from_be_bytes([self.data[self.pos], self.data[self.pos + 1]]); self.pos += 2; v }
    pub fn g2s(&mut self) -> i16 { self.g2() as i16 }
    pub fn g4(&mut self) -> i32 {
        let v = i32::from_be_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap());
        self.pos += 4;
        v
    }
    pub fn gjstr(&mut self) -> String {
        let mut s = String::new();
        while self.pos < self.data.len() {
            let b = self.g1();
            if b == 10 { break; }
            s.push(b as char);
        }
        s
    }
}

/// Bit reader for PLAYER_INFO / NPC_INFO style bit-packed sections (MSB-first, like Packet.gBit).
pub struct BitReader<'a> {
    data: &'a [u8],
    pub bit_pos: usize,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8], byte_pos: usize) -> Self { BitReader { data, bit_pos: byte_pos * 8 } }
    pub fn g_bits(&mut self, n: u32) -> u32 {
        let mut v = 0u32;
        for _ in 0..n {
            let byte = self.data.get(self.bit_pos >> 3).copied().unwrap_or(0);
            let bit = (byte >> (7 - (self.bit_pos & 7))) & 1;
            v = (v << 1) | bit as u32;
            self.bit_pos += 1;
        }
        v
    }
    pub fn byte_pos(&self) -> usize { (self.bit_pos + 7) >> 3 }
}
