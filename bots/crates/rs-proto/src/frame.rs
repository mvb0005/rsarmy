//! Server→client frame decoder: ISAAC-decrypted opcode byte, then a fixed/var-byte/var-short length from
//! prot::SERVER_SIZES (generated from the engine). An unknown opcode is fatal: nothing after it can be framed.
use crate::{isaac::Isaac, prot::{Size, SERVER_SIZES}};

#[derive(Debug)]
pub struct Frame { pub opcode: u8, pub body: Vec<u8> }

#[derive(Debug)]
pub enum FrameError { UnknownOpcode { opcode: u8, raw: u8 } }

impl std::fmt::Display for FrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self { FrameError::UnknownOpcode { opcode, raw } => write!(f, "unknown server opcode {opcode} (raw byte {raw}): desync") }
    }
}
impl std::error::Error for FrameError {}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FrameState { pub dec: crate::isaac::IsaacState, pub buf: Vec<u8>, pub opcode: Option<u8>, pub len: Option<usize> }

pub struct FrameDecoder {
    dec: Isaac,
    buf: Vec<u8>,
    // current header state (opcode decrypted exactly once)
    opcode: Option<u8>,
    len: Option<usize>,
}

impl FrameDecoder {
    pub fn new(dec: Isaac) -> Self { FrameDecoder { dec, buf: Vec::with_capacity(8192), opcode: None, len: None } }

    pub fn push(&mut self, data: &[u8]) { self.buf.extend_from_slice(data); }
    /// hot reload: cipher + unread bytes + half-parsed header
    pub fn state(&self) -> FrameState { FrameState { dec: self.dec.state(), buf: self.buf.clone(), opcode: self.opcode, len: self.len } }
    pub fn from_state(s: &FrameState) -> Self { FrameDecoder { dec: crate::isaac::Isaac::from_state(&s.dec), buf: s.buf.clone(), opcode: s.opcode, len: s.len } }

    /// Next complete frame, Ok(None) if more bytes are needed.
    pub fn next(&mut self) -> Result<Option<Frame>, FrameError> {
        let mut pos = 0usize;
        let result = loop {
            if self.opcode.is_none() {
                let Some(&raw) = self.buf.get(pos) else { break Ok(None) };
                pos += 1;
                let op = raw.wrapping_sub(self.dec.next_int() as u8);
                match SERVER_SIZES[op as usize] {
                    Size::Unknown => break Err(FrameError::UnknownOpcode { opcode: op, raw }),
                    Size::Fixed(n) => self.len = Some(n as usize),
                    _ => self.len = None,
                }
                self.opcode = Some(op);
            }
            let op = self.opcode.unwrap();
            if self.len.is_none() {
                match SERVER_SIZES[op as usize] {
                    Size::VarByte => {
                        let Some(&b) = self.buf.get(pos) else { break Ok(None) };
                        pos += 1;
                        self.len = Some(b as usize);
                    }
                    Size::VarShort => {
                        if self.buf.len() < pos + 2 { break Ok(None); }
                        self.len = Some(u16::from_be_bytes([self.buf[pos], self.buf[pos + 1]]) as usize);
                        pos += 2;
                    }
                    _ => unreachable!(),
                }
            }
            let len = self.len.unwrap();
            if self.buf.len() < pos + len { break Ok(None); }
            let body = self.buf[pos..pos + len].to_vec();
            pos += len;
            self.opcode = None;
            self.len = None;
            break Ok(Some(Frame { opcode: op, body }));
        };
        self.buf.drain(..pos);
        result
    }
}
