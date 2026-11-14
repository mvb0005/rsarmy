//! Login handshake (server side: World.onClientData, opcodes 14 then 16/18).
//!
//!  C→S  [14, login_server_byte]
//!  S→C  8 zero bytes, then 1 status byte (0 = ok), then 8-byte server seed (2× p4)
//!  C→S  [16|18, len, 0xff, p2(revision), low_mem, 9× p4(crc), rsa_len, rsa_bytes]
//!       RSA plaintext: [10, p4 seed0..3, p4 uid, jstr user, jstr pass]; seeds 2,3 = server seed hi/lo
//!  S→C  response byte; 2 = success followed by [staffmodlevel(≤2), mouse_tracked]
//!  ISAAC: client ENCRYPTS with Isaac(seed), DECRYPTS with Isaac(seed + 50 each).
use crate::{buf::Buf, isaac::Isaac, rsa::RsaKey};

pub const REVISION: u16 = 274;

pub struct LoginRequest<'a> {
    pub username: &'a str,
    pub password: &'a str,
    pub reconnect: bool,
    pub low_mem: bool,
    pub uid: i32,
    /// First 36 bytes of the server's /crc response (9 archive CRCs).
    pub crcs: &'a [u8; 36],
}

/// The bytes to send after reading the server seed, plus the (encryptor, decryptor) ISAAC pair.
pub fn build_login(req: &LoginRequest, server_seed: u64, client_seed: [i32; 2], key: &RsaKey) -> (Vec<u8>, Isaac, Isaac) {
    let seed = [client_seed[0], client_seed[1], (server_seed >> 32) as i32, server_seed as u32 as i32];

    let mut plain = Buf::new();
    plain.p1(10);
    for s in seed { plain.p4(s); }
    plain.p4(req.uid).pjstr(req.username).pjstr(req.password);
    let enc = key.encrypt(&plain.data);

    let mut rsa_block = Buf::new();
    rsa_block.p1(enc.len() as i32).pdata(&enc);

    let mut out = Buf::new();
    out.p1(if req.reconnect { 18 } else { 16 });
    out.p1((rsa_block.data.len() + 36 + 1 + 2 + 1) as i32);
    out.p1(0xff).p2(REVISION as i32).p1(req.low_mem as i32);
    out.pdata(req.crcs);
    out.pdata(&rsa_block.data);

    let encryptor = Isaac::new(&seed);
    let dec_seed: Vec<i32> = seed.iter().map(|s| s.wrapping_add(50)).collect();
    let decryptor = Isaac::new(&dec_seed);
    (out.data, encryptor, decryptor)
}

/// Human-readable login response codes (World.ts / LoginServer).
pub fn response_text(code: u8) -> &'static str {
    match code {
        1 => "retry",
        2 => "ok",
        3 => "invalid username or password",
        4 => "banned",
        5 => "already logged in",
        6 => "revision/crc/rsa mismatch (out of date)",
        7 => "world full",
        8 => "login server offline",
        9 => "too many connections from address",
        11 => "login rejected",
        13 => "could not complete login",
        15 => "x-logged",
        16 => "too many login attempts",
        17 => "members-only area",
        21 => "just left another world",
        _ => "unknown",
    }
}

/// Encode one client→server packet: ISAAC-encrypted opcode + body (with size prefix for var-length).
pub fn encode(enc: &mut Isaac, opcode: u8, len_kind: i16, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 3);
    out.push(opcode.wrapping_add(enc.next_int() as u8));
    match len_kind {
        -1 => out.push(body.len() as u8),
        -2 => out.extend_from_slice(&(body.len() as u16).to_be_bytes()),
        _ => debug_assert_eq!(body.len(), len_kind as usize, "fixed-size packet body length mismatch"),
    }
    out.extend_from_slice(body);
    out
}
