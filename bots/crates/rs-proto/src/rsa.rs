//! Textbook RSA as the webclient does it (Packet.rsaenc): c = m^e mod n over the big-endian plaintext, then
//! magnitude bytes with a leading 0 if the top bit is set (the server parses with jsbn's signed BigInteger).
use num_bigint::BigUint;

#[derive(Clone)]
pub struct RsaKey { pub n: BigUint, pub e: BigUint }

impl RsaKey {
    pub fn from_hex(n_hex: &str, e_hex: &str) -> Option<Self> {
        Some(RsaKey { n: BigUint::parse_bytes(n_hex.as_bytes(), 16)?, e: BigUint::parse_bytes(e_hex.as_bytes(), 16)? })
    }

    pub fn encrypt(&self, plain: &[u8]) -> Vec<u8> {
        let m = BigUint::from_bytes_be(plain);
        let mut out = m.modpow(&self.e, &self.n).to_bytes_be();
        if out.first().is_some_and(|b| b & 0x80 != 0) {
            out.insert(0, 0);
        }
        out
    }
}
