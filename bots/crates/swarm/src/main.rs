//! rsbot: one headless bot. Logs in over the rev-274 TCP protocol, stays online (NO_TIMEOUT keepalive; the server
//! drops TCP sockets silent for 30 s), frames every server packet, and reports what it saw.
//! ONLY ever point this at our own rsarmy worlds.
//!
//!   rsbot --user bot1 --pass botpass [--host 127.0.0.1] [--port 43594] [--web-port 8888] [--secs 60]
//!         [--tele x,z]  (::tele at t=3s; needs staff>=2, which debug worlds grant)  [--walk x,z]  (MOVE_GAMECLICK at t=6s)
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use rs_proto::{frame::FrameDecoder, local::{self, LocalPlayer, LocalUpdate}, login, prot, rsa::RsaKey, Buf};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

struct Args { host: String, port: u16, web_port: u16, user: String, pass: String, secs: u64, key: String,
    tele: Option<(i32, i32)>, walk: Option<(i32, i32)> }

fn xz(v: &str) -> Result<(i32, i32)> {
    let (a, b) = v.split_once(',').context("expected x,z")?;
    Ok((a.trim().parse()?, b.trim().parse()?))
}

fn parse_args() -> Result<Args> {
    let mut a = Args { host: "127.0.0.1".into(), port: 43594, web_port: 8888, user: String::new(), pass: "botpass".into(),
        secs: 60, key: concat!(env!("CARGO_MANIFEST_DIR"), "/../../keys/login-rsa.json").into(), tele: None, walk: None };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => a.host = v()?, "--port" => a.port = v()?.parse()?, "--web-port" => a.web_port = v()?.parse()?,
            "--user" => a.user = v()?, "--pass" => a.pass = v()?, "--secs" => a.secs = v()?.parse()?, "--key" => a.key = v()?,
            "--tele" => a.tele = Some(xz(&v()?)?), "--walk" => a.walk = Some(xz(&v()?)?),
            _ => bail!("unknown arg {k}"),
        }
    }
    if a.user.is_empty() { bail!("--user is required"); }
    Ok(a)
}

/// GET /crc0 from the world's web port (tiny HTTP/1.0 client: no deps). First 36 bytes = 9 archive CRCs.
async fn fetch_crcs(host: &str, port: u16) -> Result<[u8; 36]> {
    let mut s = TcpStream::connect((host, port)).await.context("connect web port for /crc")?;
    s.write_all(format!("GET /crc0 HTTP/1.0\r\nHost: {host}\r\n\r\n").as_bytes()).await?;
    let mut resp = Vec::new();
    s.read_to_end(&mut resp).await?;
    let split = resp.windows(4).position(|w| w == b"\r\n\r\n").context("bad HTTP response")? + 4;
    let body = &resp[split..];
    if body.len() < 36 { bail!("/crc body too short ({} bytes)", body.len()); }
    Ok(body[..36].try_into().unwrap())
}

fn rand_i32() -> i32 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(Instant::now().elapsed().as_nanos());
    (h.finish() >> 1) as i32 % 99_999_999
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args = parse_args()?;
    let keyj: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&args.key).with_context(|| format!("read key {}", args.key))?)?;
    let key = RsaKey::from_hex(keyj["n_hex"].as_str().unwrap(), keyj["e_hex"].as_str().unwrap()).context("bad key")?;
    let crcs = fetch_crcs(&args.host, args.web_port).await?;

    let t0 = Instant::now();
    let mut s = TcpStream::connect((args.host.as_str(), args.port)).await.context("connect game port")?;
    s.set_nodelay(true)?;
    s.write_all(&[14, 0]).await?;
    let mut hdr = [0u8; 17];
    s.read_exact(&mut hdr).await.context("read seed")?;
    if hdr[8] != 0 { bail!("login step 1 status {} ({})", hdr[8], login::response_text(hdr[8])); }
    let server_seed = u64::from_be_bytes(hdr[9..17].try_into().unwrap());

    let req = login::LoginRequest { username: &args.user, password: &args.pass, reconnect: false, low_mem: true, uid: 1337, crcs: &crcs };
    let (block, mut enc, dec) = login::build_login(&req, server_seed, [rand_i32(), rand_i32()], &key);
    s.write_all(&block).await?;
    let code = s.read_u8().await.context("read login response")?;
    if code != 2 { bail!("login failed: {code} ({})", login::response_text(code)); }
    let staff = s.read_u8().await?;
    let _mouse = s.read_u8().await?;
    eprintln!("[rsbot] {} logged in (staff {staff}) in {} ms", args.user, t0.elapsed().as_millis());

    let mut frames = FrameDecoder::new(dec);
    let mut counts: BTreeMap<&'static str, u64> = BTreeMap::new();
    let (mut n_frames, mut bytes_in) = (0u64, 0u64);
    let mut keepalive = tokio::time::interval(Duration::from_secs(2));
    let deadline = tokio::time::sleep(Duration::from_secs(args.secs));
    tokio::pin!(deadline);
    let mut rbuf = vec![0u8; 16384];
    let mut me = LocalPlayer::default();
    let mut last_pos = None;
    let mut actions = tokio::time::interval(Duration::from_secs(1));
    let t_login = Instant::now();
    let (mut tele_done, mut walk_done) = (args.tele.is_none(), args.walk.is_none());
    let outcome: Result<&str> = loop {
        tokio::select! {
            _ = &mut deadline => break Ok("deadline"),
            _ = actions.tick() => {
                let t = t_login.elapsed().as_secs();
                if !tele_done && t >= 3 {
                    let (x, z) = args.tele.unwrap();
                    let cmd = format!("tele {}", local::tele_arg(x, z, 0));
                    let mut body = Vec::new(); body.extend(cmd.bytes()); body.push(10);
                    s.write_all(&login::encode(&mut enc, prot::client::CLIENT_CHEAT, prot::client_len::CLIENT_CHEAT, &body)).await?;
                    eprintln!("[rsbot] t={t}s sent ::{cmd}");
                    tele_done = true;
                } else if tele_done && !walk_done && t >= 6 {
                    let (x, z) = args.walk.unwrap();
                    s.write_all(&login::encode(&mut enc, prot::client::MOVE_GAMECLICK, prot::client_len::MOVE_GAMECLICK, &local::move_click_body(x, z, false))).await?;
                    eprintln!("[rsbot] t={t}s sent MOVE_GAMECLICK -> ({x}, {z})");
                    walk_done = true;
                }
            }
            _ = keepalive.tick() => {
                s.write_all(&login::encode(&mut enc, prot::client::NO_TIMEOUT, prot::client_len::NO_TIMEOUT, &[])).await?;
            }
            r = s.read(&mut rbuf) => {
                let n = r?;
                if n == 0 { break Ok("server closed connection"); }
                bytes_in += n as u64;
                frames.push(&rbuf[..n]);
                let mut stop = None;
                loop {
                    match frames.next() {
                        Ok(Some(f)) => {
                            n_frames += 1;
                            *counts.entry(prot::server_name(f.opcode)).or_default() += 1;
                            if f.opcode == prot::server::PLAYER_INFO {
                                let u = me.on_player_info(&f.body);
                                if u != LocalUpdate::None && me.pos != last_pos {
                                    eprintln!("[rsbot] t={:.1}s {u:?} -> pos {:?}", t_login.elapsed().as_secs_f32(), me.pos);
                                    last_pos = me.pos;
                                }
                            } else if f.opcode == prot::server::REBUILD_NORMAL {
                                let mut b = Buf::from(f.body);
                                let (zx, zz) = (b.g2(), b.g2());
                                me.on_rebuild(zx, zz);
                                eprintln!("[rsbot] REBUILD_NORMAL zone ({zx}, {zz}) ≈ tile ({}, {})", zx as u32 * 8, zz as u32 * 8);
                            } else if f.opcode == prot::server::LOGOUT {
                                stop = Some(Ok("server sent LOGOUT"));
                            }
                        }
                        Ok(None) => break,
                        Err(e) => { stop = Some(Err(anyhow::Error::new(e))); break; }
                    }
                }
                if let Some(o) = stop { break o; }
            }
        }
    };
    let summary = serde_json::json!({
        "user": args.user, "secs_online": t0.elapsed().as_secs_f64(), "frames": n_frames, "bytes_in": bytes_in,
        "final_pos": me.pos, "moves": me.moves, "end": match &outcome { Ok(r) => r.to_string(), Err(e) => format!("ERROR: {e:#}") }, "opcodes": counts,
    });
    println!("{}", serde_json::to_string_pretty(&summary)?);
    outcome.map(|_| ())
}
