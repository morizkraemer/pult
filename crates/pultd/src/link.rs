//! Ableton Link tempo, read from the network (Pult addition, MA3 has no
//! Link). pultd only listens: it joins the Link discovery group, reads the
//! timeline every peer announces and takes the tempo of the session most
//! peers are in. It does not announce itself, so other Link apps don't
//! count it as a peer and it never changes their tempo.
//!
//! Turned on with the show's `ui.link` setting (Menu > Network). Speed
//! masters set to Link follow the tempo (`EngineState::follow_link`).

use crate::engine::{lock, Shared};
use serde::Serialize;
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

/// Link's discovery multicast group and port.
const GROUP: Ipv4Addr = Ipv4Addr::new(224, 76, 78, 75);
const PORT: u16 = 20808;
const HEADER: &[u8; 8] = b"_asdp_v\x01";
const ALIVE: u8 = 1;
const RESPONSE: u8 = 2;
const BYEBYE: u8 = 3;

/// What the Network page shows.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct LinkStatus {
    pub enabled: bool,
    /// Link apps seen in the session pultd follows.
    pub peers: usize,
    /// Session tempo in BPM, `None` with no peers.
    pub tempo: Option<f64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy)]
struct Peer {
    session: [u8; 8],
    /// Microseconds per beat.
    micros_per_beat: i64,
    seen: Instant,
    ttl: Duration,
}

/// One discovery message: who sent it, and its timeline if it has one.
#[derive(Debug, PartialEq)]
pub struct Message {
    pub kind: u8,
    pub ttl: u8,
    pub node: [u8; 8],
    pub micros_per_beat: Option<i64>,
    pub session: Option<[u8; 8]>,
}

/// Parses a Link v1 discovery packet: header, message type, ttl, group,
/// node id, then entries of (four-char key, u32 size, value).
pub fn parse(b: &[u8]) -> Option<Message> {
    if b.len() < 20 || &b[..8] != HEADER {
        return None;
    }
    let (kind, ttl) = (b[8], b[9]);
    let node: [u8; 8] = b[12..20].try_into().ok()?;
    let mut m = Message {
        kind,
        ttl,
        node,
        micros_per_beat: None,
        session: None,
    };
    let mut i = 20;
    while i + 8 <= b.len() {
        let key = &b[i..i + 4];
        let size = u32::from_be_bytes(b[i + 4..i + 8].try_into().ok()?) as usize;
        let v = b.get(i + 8..i + 8 + size)?;
        match key {
            b"tmln" if size >= 8 => {
                m.micros_per_beat = Some(i64::from_be_bytes(v[..8].try_into().ok()?))
            }
            b"sess" if size >= 8 => m.session = v[..8].try_into().ok(),
            _ => {}
        }
        i += 8 + size;
    }
    Some(m)
}

#[derive(Default)]
struct Peers(HashMap<[u8; 8], Peer>);

impl Peers {
    fn take(&mut self, m: Message, now: Instant) {
        match m.kind {
            BYEBYE => {
                self.0.remove(&m.node);
            }
            ALIVE | RESPONSE => {
                if let (Some(mpb), Some(session)) = (m.micros_per_beat, m.session) {
                    if mpb > 0 {
                        let ttl = Duration::from_secs(m.ttl.max(1) as u64);
                        self.0.insert(
                            m.node,
                            Peer {
                                session,
                                micros_per_beat: mpb,
                                seen: now,
                                ttl,
                            },
                        );
                    }
                }
            }
            _ => {}
        }
    }

    fn expire(&mut self, now: Instant) {
        self.0.retain(|_, p| now.duration_since(p.seen) <= p.ttl);
    }

    /// The session most peers are in, its peer count and tempo (the
    /// newest announcement in it wins).
    fn session(&self) -> (usize, Option<f64>) {
        let mut counts: HashMap<[u8; 8], usize> = HashMap::new();
        for p in self.0.values() {
            *counts.entry(p.session).or_default() += 1;
        }
        let Some((&best, &n)) = counts
            .iter()
            .max_by_key(|(id, n)| (**n, std::cmp::Reverse(**id)))
        else {
            return (0, None);
        };
        let tempo = self
            .0
            .values()
            .filter(|p| p.session == best)
            .max_by_key(|p| p.seen)
            .map(|p| (60_000_000.0 / p.micros_per_beat as f64 * 100.0).round() / 100.0);
        (n, tempo)
    }
}

fn open() -> std::io::Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    // Other Link apps on this machine listen on the same port.
    s.set_reuse_address(true)?;
    #[cfg(unix)]
    s.set_reuse_port(true)?;
    s.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, PORT).into())?;
    s.set_read_timeout(Some(Duration::from_millis(100)))?;
    let s: UdpSocket = s.into();
    join(&s)?;
    Ok(s)
}

/// Joins the group on every IPv4 interface (again later for interfaces
/// that came up since; "already joined" is fine).
fn join(s: &UdpSocket) -> std::io::Result<()> {
    let mut any = false;
    let mut last = None;
    for a in if_addrs::get_if_addrs().unwrap_or_default() {
        if let std::net::IpAddr::V4(ip) = a.ip() {
            match s.join_multicast_v4(&GROUP, &ip) {
                Ok(()) => any = true,
                Err(e) if e.raw_os_error() == Some(libc_eaddrinuse()) => any = true,
                Err(e) => last = Some(e),
            }
        }
    }
    match (any, last) {
        (false, Some(e)) => Err(e),
        _ => Ok(()),
    }
}

/// EADDRINUSE: the group is already joined on that interface.
fn libc_eaddrinuse() -> i32 {
    if cfg!(target_os = "macos") {
        48
    } else {
        98
    }
}

pub fn spawn(engine: Shared) {
    std::thread::Builder::new()
        .name("link".into())
        .spawn(move || run(engine))
        .expect("spawn link thread");
}

fn run(engine: Shared) {
    let mut sock: Option<UdpSocket> = None;
    let mut peers = Peers::default();
    let mut buf = [0u8; 1500];
    let mut joined = Instant::now();
    let mut retry = Instant::now();
    let mut error = None;
    loop {
        let enabled = lock(&engine).link_enabled();
        let now = Instant::now();
        if !enabled {
            sock = None;
            peers.0.clear();
            error = None;
        } else if sock.is_none() && now >= retry {
            match open() {
                Ok(s) => {
                    sock = Some(s);
                    joined = now;
                    error = None;
                }
                Err(e) => {
                    tracing::warn!("Ableton Link: can't listen on UDP {PORT}: {e}");
                    error = Some(format!("can't listen on UDP {PORT}: {e}"));
                    retry = now + Duration::from_secs(5);
                }
            }
        }
        match &sock {
            Some(s) => {
                if now.duration_since(joined) > Duration::from_secs(10) {
                    let _ = join(s);
                    joined = now;
                }
                // Read what is waiting (the timeout ends the wait), then report.
                for _ in 0..64 {
                    match s.recv(&mut buf) {
                        Ok(n) => {
                            if let Some(m) = parse(&buf[..n]) {
                                peers.take(m, Instant::now());
                            }
                        }
                        Err(_) => break,
                    }
                }
            }
            None => std::thread::sleep(Duration::from_millis(250)),
        }
        peers.expire(Instant::now());
        let (n, tempo) = peers.session();
        let status = LinkStatus {
            enabled,
            peers: n,
            tempo,
            error: error.clone(),
        };
        lock(&engine).set_link(status);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // An alive message from a real Link peer at 127.5 BPM (rusty_link 0.4.9).
    const ALIVE_127_5: &str = "5f617364705f7601010500004b66664022516a33746d6c6e000000180000000000072e3c0000000000000323000000000000000073657373000000084b66664022516a33737473740000001100000000000000000000000000000000006d657034000000067f000001aec3";

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn reads_tempo_and_session_of_a_real_peer() {
        let m = parse(&hex(ALIVE_127_5)).unwrap();
        assert_eq!(m.kind, ALIVE);
        assert_eq!(m.ttl, 5);
        assert_eq!(m.session, Some(m.node));
        let mut p = Peers::default();
        p.take(m, Instant::now());
        let (n, t) = p.session();
        assert_eq!(n, 1);
        assert!((t.unwrap() - 127.5).abs() < 0.001, "{t:?}");
    }

    #[test]
    fn byebye_and_garbage() {
        let mut b = hex(ALIVE_127_5);
        let mut p = Peers::default();
        p.take(parse(&b).unwrap(), Instant::now());
        b[8] = BYEBYE;
        p.take(parse(&b).unwrap(), Instant::now());
        assert_eq!(p.session(), (0, None));
        assert!(parse(b"hello").is_none());
        // A truncated entry is refused, not read past the end.
        assert!(parse(&hex(ALIVE_127_5)[..40]).is_none());
    }

    #[test]
    fn biggest_session_wins() {
        let mut p = Peers::default();
        let now = Instant::now();
        let peer = |s: u8, mpb| Peer {
            session: [s; 8],
            micros_per_beat: mpb,
            seen: now,
            ttl: Duration::from_secs(5),
        };
        p.0.insert([1; 8], peer(1, 500_000));
        p.0.insert([2; 8], peer(2, 400_000));
        p.0.insert([3; 8], peer(2, 400_000));
        assert_eq!(p.session(), (2, Some(150.0)));
        p.expire(now + Duration::from_secs(6));
        assert_eq!(p.session(), (0, None));
    }
}
