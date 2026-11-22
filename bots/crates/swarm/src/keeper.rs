//! The session keeper (docs/BOTS.md "Deploys without logouts"). A sidecar in the swarm pod holds the bots' TCP
//! sockets while the army container is replaced by a new image. Containers in one pod share a network namespace, so a
//! socket stays valid across the container restart, and only the army container restarts (the pod and the keeper
//! stay). The army hands its sockets over on SIGTERM (if the pod isn't being deleted), takes them back on start, and
//! resumes each session from the hot reload's snapshot (`.tui/rcarmy-resume.json`).
//!
//! Wire: a Unix SOCK_SEQPACKET socket (message boundaries kept). Each message is JSON; sockets ride along as
//! SCM_RIGHTS, at most `CHUNK` per message, in the order of the message's `names`.
//!   army → keeper: {"op":"put","names":[..],"last":bool} + fds   ← {"ok":true}
//!                  {"op":"get"}                                  ← {"names":[..],"last":bool} + fds (repeated)
//!                  {"op":"ack"}   (the keeper closes its copies: from now on the army owns them)
//!                  {"op":"info"}                                 ← {"held":n,"age_s":s}
//! The keeper drops what nobody takes within `HOLD_MAX` (a broken image must not leave bots "online" forever).
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::time::Duration;

use anyhow::{bail, Context, Result};

pub const CHUNK: usize = 200; // < SCM_MAX_FD (253)
pub const HOLD_MAX: Duration = Duration::from_secs(600);
const MSG_MAX: usize = 64 * 1024;

/// The keeper's socket path (env RSARMY_KEEPER), if this process runs next to one.
pub fn path() -> Option<String> { std::env::var("RSARMY_KEEPER").ok().filter(|p| !p.is_empty()) }

fn sockaddr(path: &str) -> Result<(libc::sockaddr_un, libc::socklen_t)> {
    let mut a: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    a.sun_family = libc::AF_UNIX as libc::sa_family_t;
    let b = path.as_bytes();
    if b.len() >= a.sun_path.len() { bail!("socket path too long: {path}"); }
    for (i, c) in b.iter().enumerate() { a.sun_path[i] = *c as libc::c_char; }
    Ok((a, (std::mem::size_of::<libc::sa_family_t>() + b.len() + 1) as libc::socklen_t))
}

fn seqpacket() -> Result<OwnedFd> {
    let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC, 0) };
    if fd < 0 { bail!("socket: {}", std::io::Error::last_os_error()); }
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// Bind and listen (the keeper side). A stale socket file from an earlier keeper is removed first.
pub fn listen(path: &str) -> Result<OwnedFd> {
    let _ = std::fs::remove_file(path);
    let s = seqpacket()?;
    let (a, len) = sockaddr(path)?;
    if unsafe { libc::bind(s.as_raw_fd(), &a as *const _ as *const libc::sockaddr, len) } < 0 { bail!("bind {path}: {}", std::io::Error::last_os_error()); }
    if unsafe { libc::listen(s.as_raw_fd(), 8) } < 0 { bail!("listen: {}", std::io::Error::last_os_error()); }
    Ok(s)
}

pub fn accept(l: &OwnedFd) -> Result<OwnedFd> {
    let fd = unsafe { libc::accept4(l.as_raw_fd(), std::ptr::null_mut(), std::ptr::null_mut(), libc::SOCK_CLOEXEC) };
    if fd < 0 { bail!("accept: {}", std::io::Error::last_os_error()); }
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

pub fn connect(path: &str) -> Result<OwnedFd> {
    let s = seqpacket()?;
    let (a, len) = sockaddr(path)?;
    if unsafe { libc::connect(s.as_raw_fd(), &a as *const _ as *const libc::sockaddr, len) } < 0 { bail!("connect {path}: {}", std::io::Error::last_os_error()); }
    // bounded: a stuck keeper must not hang a shutdown
    let tv = libc::timeval { tv_sec: 10, tv_usec: 0 };
    unsafe {
        libc::setsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_RCVTIMEO, &tv as *const _ as *const libc::c_void, std::mem::size_of::<libc::timeval>() as u32);
        libc::setsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_SNDTIMEO, &tv as *const _ as *const libc::c_void, std::mem::size_of::<libc::timeval>() as u32);
    }
    Ok(s)
}

/// One message with optional fds attached.
pub fn send(sock: &OwnedFd, msg: &serde_json::Value, fds: &[RawFd]) -> Result<()> {
    let body = serde_json::to_vec(msg)?;
    if body.len() > MSG_MAX { bail!("message too big ({} bytes)", body.len()); }
    let mut iov = libc::iovec { iov_base: body.as_ptr() as *mut libc::c_void, iov_len: body.len() };
    let cmsg_space = unsafe { libc::CMSG_SPACE((fds.len() * std::mem::size_of::<RawFd>()) as u32) } as usize;
    let mut cbuf = vec![0u8; cmsg_space.max(1)];
    let mut m: libc::msghdr = unsafe { std::mem::zeroed() };
    m.msg_iov = &mut iov; m.msg_iovlen = 1;
    if !fds.is_empty() {
        m.msg_control = cbuf.as_mut_ptr() as *mut libc::c_void; m.msg_controllen = cmsg_space as _;
        unsafe {
            let c = libc::CMSG_FIRSTHDR(&m);
            (*c).cmsg_level = libc::SOL_SOCKET; (*c).cmsg_type = libc::SCM_RIGHTS;
            (*c).cmsg_len = libc::CMSG_LEN((fds.len() * std::mem::size_of::<RawFd>()) as u32) as _;
            std::ptr::copy_nonoverlapping(fds.as_ptr(), libc::CMSG_DATA(c) as *mut RawFd, fds.len());
        }
    }
    let n = unsafe { libc::sendmsg(sock.as_raw_fd(), &m, libc::MSG_NOSIGNAL) };
    if n < 0 { bail!("sendmsg: {}", std::io::Error::last_os_error()); }
    Ok(())
}

/// One message and the fds that came with it (owned: they close if dropped).
pub fn recv(sock: &OwnedFd) -> Result<(serde_json::Value, Vec<OwnedFd>)> {
    let mut body = vec![0u8; MSG_MAX];
    let mut iov = libc::iovec { iov_base: body.as_mut_ptr() as *mut libc::c_void, iov_len: body.len() };
    let cmsg_space = unsafe { libc::CMSG_SPACE((CHUNK * std::mem::size_of::<RawFd>()) as u32) } as usize;
    let mut cbuf = vec![0u8; cmsg_space];
    let mut m: libc::msghdr = unsafe { std::mem::zeroed() };
    m.msg_iov = &mut iov; m.msg_iovlen = 1;
    m.msg_control = cbuf.as_mut_ptr() as *mut libc::c_void; m.msg_controllen = cmsg_space as _;
    let n = unsafe { libc::recvmsg(sock.as_raw_fd(), &mut m, libc::MSG_CMSG_CLOEXEC) };
    if n < 0 { bail!("recvmsg: {}", std::io::Error::last_os_error()); }
    if n == 0 { bail!("peer closed"); }
    let mut fds = vec![];
    unsafe {
        let mut c = libc::CMSG_FIRSTHDR(&m);
        while !c.is_null() {
            if (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_RIGHTS {
                let k = ((*c).cmsg_len as usize - libc::CMSG_LEN(0) as usize) / std::mem::size_of::<RawFd>();
                let p = libc::CMSG_DATA(c) as *const RawFd;
                for i in 0..k { fds.push(OwnedFd::from_raw_fd(*p.add(i))); }
            }
            c = libc::CMSG_NXTHDR(&m, c);
        }
    }
    if m.msg_flags & libc::MSG_CTRUNC != 0 { bail!("fds truncated (more than {CHUNK} in one message?)"); }
    let v = serde_json::from_slice(&body[..n as usize]).context("bad message")?;
    Ok((v, fds))
}

/// Army side: hand these sockets (name, fd) to the keeper. The caller exits afterwards; its own copies close then.
pub fn put(path: &str, items: &[(String, RawFd)]) -> Result<usize> {
    let s = connect(path)?;
    let chunks: Vec<&[(String, RawFd)]> = if items.is_empty() { vec![&[]] } else { items.chunks(CHUNK).collect() };
    let last = chunks.len() - 1;
    for (i, c) in chunks.iter().enumerate() {
        let names: Vec<&str> = c.iter().map(|(n, _)| n.as_str()).collect();
        let fds: Vec<RawFd> = c.iter().map(|(_, f)| *f).collect();
        send(&s, &serde_json::json!({ "op": "put", "names": names, "last": i == last }), &fds)?;
        let (r, _) = recv(&s)?;
        if r["ok"] != true { bail!("keeper refused: {r}"); }
    }
    Ok(items.len())
}

/// Army side, on start: take every socket the keeper holds (empty when it holds none), then ack.
pub fn take(path: &str) -> Result<Vec<(String, OwnedFd)>> {
    let s = connect(path)?;
    send(&s, &serde_json::json!({ "op": "get" }), &[])?;
    let mut out = vec![];
    loop {
        let (r, fds) = recv(&s)?;
        let names: Vec<String> = serde_json::from_value(r["names"].clone()).unwrap_or_default();
        if names.len() != fds.len() { bail!("{} names but {} fds", names.len(), fds.len()); }
        out.extend(names.into_iter().zip(fds));
        if r["last"] != false { break; }
    }
    send(&s, &serde_json::json!({ "op": "ack" }), &[])?;
    Ok(out)
}

/// The keeper's loop (bin/keeper.rs): one client at a time; holds what was put until someone takes it.
pub fn serve(path: &str) -> Result<()> {
    let l = listen(path)?;
    eprintln!("[keeper] listening on {path}");
    let mut held: Vec<(String, OwnedFd)> = vec![];
    let mut since: Option<std::time::Instant> = None;
    // a held set nobody takes is dropped after HOLD_MAX: poll accept with a timeout
    loop {
        let mut p = libc::pollfd { fd: l.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let r = unsafe { libc::poll(&mut p, 1, 5000) };
        if since.is_some_and(|t| t.elapsed() > HOLD_MAX) {
            eprintln!("[keeper] nobody took {} sockets in {} s: closing them (those bots log out)", held.len(), HOLD_MAX.as_secs());
            held.clear(); since = None;
        }
        if r <= 0 { continue; }
        let c = match accept(&l) { Ok(c) => c, Err(e) => { eprintln!("[keeper] {e}"); continue } };
        let tv = libc::timeval { tv_sec: 10, tv_usec: 0 };
        unsafe { libc::setsockopt(c.as_raw_fd(), libc::SOL_SOCKET, libc::SO_RCVTIMEO, &tv as *const _ as *const libc::c_void, std::mem::size_of::<libc::timeval>() as u32); }
        loop {
            let (m, fds) = match recv(&c) { Ok(x) => x, Err(_) => break };
            match m["op"].as_str() {
                Some("put") => {
                    let names: Vec<String> = serde_json::from_value(m["names"].clone()).unwrap_or_default();
                    if names.len() != fds.len() { let _ = send(&c, &serde_json::json!({ "ok": false, "error": "names/fds mismatch" }), &[]); break; }
                    held.extend(names.into_iter().zip(fds));
                    since = Some(std::time::Instant::now());
                    let _ = send(&c, &serde_json::json!({ "ok": true, "held": held.len() }), &[]);
                    if m["last"] == true { eprintln!("[keeper] holding {} sockets", held.len()); }
                }
                Some("get") => {
                    let chunks: Vec<&[(String, OwnedFd)]> = if held.is_empty() { vec![&[]] } else { held.chunks(CHUNK).collect() };
                    let last = chunks.len() - 1;
                    let mut ok = true;
                    for (i, ch) in chunks.iter().enumerate() {
                        let names: Vec<&str> = ch.iter().map(|(n, _)| n.as_str()).collect();
                        let fds: Vec<RawFd> = ch.iter().map(|(_, f)| f.as_raw_fd()).collect();
                        if send(&c, &serde_json::json!({ "names": names, "last": i == last }), &fds).is_err() { ok = false; break; }
                    }
                    if !ok { break; }
                }
                Some("ack") => {
                    if !held.is_empty() { eprintln!("[keeper] handed {} sockets over", held.len()); }
                    held.clear(); since = None; break;
                }
                Some("info") => { let _ = send(&c, &serde_json::json!({ "held": held.len(), "age_s": since.map(|t| t.elapsed().as_secs()) }), &[]); }
                _ => break,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// Real TCP sockets survive a round trip through the keeper and still carry data both ways.
    #[test]
    fn sockets_round_trip_through_the_keeper() {
        let dir = std::env::temp_dir().join(format!("keeper-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("k.sock").to_string_lossy().to_string();
        let p2 = path.clone();
        std::thread::spawn(move || { let _ = serve(&p2); });
        std::thread::sleep(Duration::from_millis(200));

        // 250 connections: more than one CHUNK
        let srv = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = srv.local_addr().unwrap();
        let mut clients = vec![]; let mut servers = vec![];
        for _ in 0..250 { clients.push(std::net::TcpStream::connect(addr).unwrap()); servers.push(srv.accept().unwrap().0); }
        let items: Vec<(String, RawFd)> = clients.iter().enumerate().map(|(i, c)| (format!("bot{i}"), c.as_raw_fd())).collect();
        assert_eq!(put(&path, &items).unwrap(), 250);
        drop(clients); // the "old army" exits: only the keeper's copies keep the connections open

        let back = take(&path).unwrap();
        assert_eq!(back.len(), 250);
        let (name, fd) = &back[137];
        assert_eq!(name, "bot137");
        let mut c: std::net::TcpStream = unsafe { std::net::TcpStream::from_raw_fd(libc::dup(fd.as_raw_fd())) };
        c.write_all(b"hi").unwrap();
        let mut buf = [0u8; 2]; servers[137].read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"hi");
        servers[137].write_all(b"yo").unwrap();
        c.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"yo");
        // after the ack the keeper holds nothing
        assert!(take(&path).unwrap().is_empty());
    }
}
