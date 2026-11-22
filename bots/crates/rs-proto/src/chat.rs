//! Chat on the wire: WordPack (server/engine/src/wordenc/WordPack.ts), base37 names (util/JString.ts), and the client
//! messages MESSAGE_PUBLIC / MESSAGE_PRIVATE / FRIENDLIST_ADD / FRIENDLIST_DEL plus the server's MESSAGE_PRIVATE.
//! docs/toolkit/09-chat-market.md phase 1.
use crate::buf::Buf;

const CHAR_LOOKUP: [char; 61] = [
    ' ', 'e', 't', 'a', 'o', 'i', 'h', 'n', 's', 'r', 'd', 'l', 'u', 'm', 'w', 'c', 'y', 'f', 'g', 'p', 'b', 'v', 'k', 'x', 'j', 'q', 'z',
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ' ', '!', '?', '.', ',', ':', ';', '(', ')', '-', '&', '*', '\\', '\'', '@', '#', '+',
    '=', '£', '$', '%', '"', '[', ']',
];

/// WordPack.pack: lower-cased, at most 80 characters, unknown characters become a space. Two characters per byte.
pub fn pack(input: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut carry: i32 = -1;
    for c in input.chars().take(80).flat_map(|c| c.to_lowercase()).take(80) {
        let mut index = CHAR_LOOKUP.iter().position(|&k| k == c).unwrap_or(0) as i32;
        if index > 12 { index += 195; }
        if carry == -1 {
            if index < 13 { carry = index; } else { out.push(index as u8); }
        } else if index < 13 {
            out.push(((carry << 4) + index) as u8);
            carry = -1;
        } else {
            out.push(((carry << 4) + (index >> 4)) as u8);
            carry = index & 0xf;
        }
    }
    if carry != -1 { out.push((carry << 4) as u8); }
    out
}

/// WordPack.unpack: the first `data.len()` bytes, at most 80 characters, in sentence case (the engine's output:
/// "Hello from hal forger"; an odd character count leaves a trailing space)
pub fn unpack(data: &[u8]) -> String {
    let mut chars: Vec<char> = Vec::with_capacity(80);
    let mut carry: i32 = -1;
    let at = |i: i32| CHAR_LOOKUP.get(i as usize).copied().unwrap_or(' ');
    'outer: for &b in data {
        if chars.len() >= 80 { break; }
        for nibble in [(b >> 4) as i32 & 0xf, b as i32 & 0xf] {
            if carry != -1 { chars.push(at((carry << 4) + nibble - 195)); carry = -1; }
            else if nibble < 13 { chars.push(at(nibble)); }
            else { carry = nibble; }
            if chars.len() > 80 { break 'outer; }
        }
    }
    chars.truncate(80);
    sentence_case(&chars.iter().collect::<String>())
}

fn sentence_case(s: &str) -> String {
    let mut punct = true;
    s.to_lowercase().chars().map(|c| {
        let mut o = c;
        if punct && c.is_ascii_lowercase() { o = c.to_ascii_uppercase(); punct = false; }
        if c == '.' || c == '!' { punct = true; }
        o
    }).collect()
}

/// JString.toBase37: the first 12 characters, letters and digits only (anything else counts as 0, like the engine)
pub fn to_base37(name: &str) -> u64 {
    let mut l: u64 = 0;
    for c in name.trim().chars().take(12) {
        l = l.wrapping_mul(37);
        let c = c as u32;
        if (0x41..=0x5a).contains(&c) { l += (c + 1 - 0x41) as u64; }
        else if (0x61..=0x7a).contains(&c) { l += (c + 1 - 0x61) as u64; }
        else if (0x30..=0x39).contains(&c) { l += (c + 27 - 0x30) as u64; }
    }
    while l != 0 && l % 37 == 0 { l /= 37; }
    l
}

/// JString.fromBase37 (lower case, '_' for spaces); None for an invalid value
pub fn from_base37(mut v: u64) -> Option<String> {
    if v >= 6582952005840035281 || v % 37 == 0 { return None; }
    const L: &[u8; 37] = b"_abcdefghijklmnopqrstuvwxyz0123456789";
    let mut s = Vec::new();
    while v != 0 { s.push(L[(v % 37) as usize]); v /= 37; }
    s.reverse();
    String::from_utf8(s).ok()
}

/// the form two names compare in: base37's, so "Hal Forger", "hal_forger" and "HAL FORGER" are one
pub fn norm_name(name: &str) -> String { from_base37(to_base37(name)).unwrap_or_default() }

pub fn p8(b: &mut Buf, v: u64) { b.p4((v >> 32) as i32); b.p4(v as u32 as i32); }
pub fn g8(b: &mut Buf) -> u64 { let hi = b.g4() as u32 as u64; (hi << 32) | b.g4() as u32 as u64 }

/// MESSAGE_PUBLIC body: colour (0..=11), effect (0..=2), packed text. The server allows at most 100 packed bytes.
pub fn message_public(colour: u8, effect: u8, text: &str) -> Vec<u8> {
    let mut b = vec![colour, effect];
    b.extend(pack(text));
    b
}

/// MESSAGE_PRIVATE (client) body: the recipient's base37 name, packed text
pub fn message_private(to: &str, text: &str) -> Vec<u8> {
    let mut b = Buf::new();
    p8(&mut b, to_base37(to));
    b.pdata(&pack(text));
    b.data
}

/// FRIENDLIST_ADD / FRIENDLIST_DEL body: the base37 name
pub fn friend_body(name: &str) -> Vec<u8> { let mut b = Buf::new(); p8(&mut b, to_base37(name)); b.data }

/// a private message the server delivered (MessagePrivateEncoder: from base37, message id, staff level, packed text)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivateIn { pub from: String, pub id: i32, pub staff: u8, pub text: String }

pub fn parse_private_in(body: &[u8]) -> Option<PrivateIn> {
    if body.len() < 13 { return None; }
    let mut b = Buf::from(body.to_vec());
    let from = from_base37(g8(&mut b)).unwrap_or_else(|| "invalid_name".into());
    let id = b.g4();
    let staff = b.g1();
    Some(PrivateIn { from, id, staff, text: unpack(&body[13..]) })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex(s: &str) -> Vec<u8> { (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect() }

    // vectors from the engine's own WordPack (tsx, 2026-11-22)
    #[test]
    fn pack_matches_the_engine() {
        assert_eq!(pack("hello from Hal Forger"), hex("61bb40d494d0063b0d449d5190"));
        assert_eq!(pack("wtb coins 5000!"), hex("d12d70d245780e3dededee90"));
        assert_eq!(pack("a"), hex("30"));
        assert_eq!(pack("Hi, 2 (x) & £$%\"[]@#+=*\\'-:;"), hex("65ec0e00efdaf00f20fafbfcfdfefff6f7f8f9f3f4f5f1edee"));
        assert_eq!(pack("zzzq xjk"), hex("dddddddc0dadbd90"));
    }

    #[test]
    fn unpack_matches_the_engine() {
        assert_eq!(unpack(&hex("61bb40d494d0063b0d449d5190")), "Hello from hal forger ");
        assert_eq!(unpack(&hex("d12d70d245780e3dededee90")), "Wtb coins 5000! ");
        assert_eq!(unpack(&hex("30")), "A ");
        assert_eq!(unpack(&hex("65ec0e00efdaf00f20fafbfcfdfefff6f7f8f9f3f4f5f1edee")), "Hi, 2 (x) & £$%\"[]@#+=*\\'-:;");
    }

    #[test]
    fn round_trip_and_cap() {
        for s in ["wtb coins 50", "i need a pickaxe.", "x"] { assert_eq!(unpack(&pack(s)).trim_end().to_lowercase(), s); }
        assert_eq!(unpack(&pack(&"a".repeat(200))).len(), 80);
    }

    #[test]
    fn base37_matches_the_engine() {
        assert_eq!(to_base37("Hal Forger"), 1044346025437830);
        assert_eq!(to_base37("Tia Glazer"), 2630942550848043);
        assert_eq!(from_base37(124709269104).as_deref(), Some("akvoninv"));
        assert_eq!(from_base37(to_base37("Hal Forger")).as_deref(), Some("hal_forger"));
        assert_eq!(norm_name("HAL FORGER"), norm_name("hal_forger"));
    }

    #[test]
    fn private_round_trip() {
        let sent = message_private("Hal Forger", "ok");
        assert_eq!(&sent[..8], &1044346025437830u64.to_be_bytes());
        // what the server's encoder makes of a message from Tia: p8 from, p4 id, p1 staff, packed
        let mut b = Buf::new();
        p8(&mut b, to_base37("Tia Glazer")); b.p4(7); b.p1(0); b.pdata(&pack("hi there"));
        let m = parse_private_in(&b.data).unwrap();
        assert_eq!((m.from.as_str(), m.id, m.staff, m.text.as_str()), ("tia_glazer", 7, 0, "Hi there"));
    }

    #[test]
    fn public_body() {
        assert_eq!(message_public(0, 0, "a"), vec![0, 0, 0x30]);
        assert_eq!(friend_body("Hal Forger").len(), 8);
    }
}
