//! Golden tests against fixtures produced by the ENGINE's own code (scripts/gen-fixtures.sh).
use rs_proto::{isaac::Isaac, rsa::RsaKey};

#[test]
fn isaac_matches_engine() {
    let v: serde_json::Value = serde_json::from_str(include_str!("fixtures/isaac.json")).unwrap();
    for case in v.as_array().unwrap() {
        let seed: Vec<i32> = case["seed"].as_array().unwrap().iter().map(|x| x.as_i64().unwrap() as i32).collect();
        let mut r = Isaac::new(&seed);
        for (i, want) in case["outputs"].as_array().unwrap().iter().enumerate() {
            assert_eq!(r.next_int() as i32, want.as_i64().unwrap() as i32, "seed {seed:?} output {i}");
        }
    }
}

#[test]
fn rsa_matches_engine() {
    let v: serde_json::Value = serde_json::from_str(include_str!("fixtures/rsa.json")).unwrap();
    let key = RsaKey::from_hex(v["n_hex"].as_str().unwrap(), v["e_hex"].as_str().unwrap()).unwrap();
    let bytes = |k: &str| -> Vec<u8> { v[k].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as u8).collect() };
    assert_eq!(key.encrypt(&bytes("plain")), bytes("cipher"));
}

#[test]
fn frame_decoder_splits_fixed_and_var_packets() {
    use rs_proto::{frame::FrameDecoder, login::encode, prot::server};
    // encrypt like the server would: same ISAAC seed on both sides
    let mut srv = Isaac::new(&[5, 6, 7, 8]);
    let mut wire = Vec::new();
    wire.extend(encode(&mut srv, server::REBUILD_NORMAL, 4, &[1, 2, 3, 4]));
    wire.extend(encode(&mut srv, server::PLAYER_INFO, -2, &vec![9u8; 300]));
    wire.extend(encode(&mut srv, server::LOGOUT, 0, &[]));
    let mut dec = FrameDecoder::new(Isaac::new(&[5, 6, 7, 8]));
    // feed byte by byte to exercise partial headers
    let mut got = Vec::new();
    for b in wire {
        dec.push(&[b]);
        while let Some(f) = dec.next().unwrap() { got.push((f.opcode, f.body.len())); }
    }
    assert_eq!(got, vec![(server::REBUILD_NORMAL, 4), (server::PLAYER_INFO, 300), (server::LOGOUT, 0)]);
}
