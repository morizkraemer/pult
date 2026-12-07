//! The fixed-rate output loop, Art-Net and sACN sockets.
//!
//! The loop runs on its own OS thread so WebSocket traffic can never delay a
//! frame. Each frame it locks the engine only to render, then sends outside
//! the lock. Every routed universe is sent every frame, which doubles as the
//! Art-Net keep-alive (backdrop drops to neutral 3 s after Art-Net stops).

use crate::engine::Shared;
use pult_artnet::{art_dmx, art_poll_reply, opcode, PollReplyInfo, Sequencer, OP_POLL, PORT};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

pub struct OutputConfig {
    pub fps: f64,
    /// Command line: every Art-Net route goes here (`--artnet-dest`).
    pub destination_override: Option<String>,
    /// Command line: send from this IPv4, whatever the show says (`--artnet-bind`).
    pub interface_override: Option<Ipv4Addr>,
    /// Command line: no sACN at all (`--no-sacn`).
    pub sacn_off: bool,
    /// sACN component id; should stay the same across restarts.
    pub sacn_cid: [u8; 16],
}

enum Packet {
    ArtNet {
        addr: SocketAddr,
        port_address: u16,
        buf: [u8; 512],
    },
    Sacn {
        addr: SocketAddr,
        universe: u16,
        priority: u8,
        options: u8,
        buf: [u8; 512],
    },
}

/// E1.31 options bit: the source stops sending this universe.
const STREAM_TERMINATED: u8 = 0x40;

/// The sockets output goes through, bound to one local address. Rebound
/// when the show's interface setting changes.
struct Sockets {
    ip: Ipv4Addr,
    artnet: UdpSocket,
    sacn: UdpSocket,
}

impl Sockets {
    fn bind(ip: Ipv4Addr) -> std::io::Result<Sockets> {
        let (artnet, _) = bind_socket(ip)?;
        Ok(Sockets {
            ip,
            artnet,
            sacn: sacn_socket(ip)?,
        })
    }
}

/// A socket for sACN: multicast TTL 4, multicast out of `ip`'s interface.
pub fn sacn_socket(ip: Ipv4Addr) -> std::io::Result<UdpSocket> {
    let s = UdpSocket::bind((ip, 0))?;
    s.set_multicast_ttl_v4(4)?;
    if !ip.is_unspecified() {
        socket2::SockRef::from(&s).set_multicast_if_v4(&ip)?;
    }
    Ok(s)
}

/// IPv4 addresses of this machine's network interfaces, for the Setup view.
pub fn interfaces() -> Vec<serde_json::Value> {
    let mut out: Vec<serde_json::Value> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.ip() {
            IpAddr::V4(ip) => Some(serde_json::json!({
                "name": i.name,
                "ip": ip.to_string(),
                "loopback": ip.is_loopback(),
            })),
            _ => None,
        })
        .collect();
    out.sort_by_key(|v| v["ip"].as_str().map(str::to_string));
    out
}

pub fn spawn_output(
    engine: Shared,
    socket: UdpSocket,
    cfg: OutputConfig,
) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("pult-output".into())
        .spawn(move || output_loop(engine, socket, cfg))
        .expect("spawn output thread")
}

fn output_loop(engine: Shared, socket: UdpSocket, cfg: OutputConfig) {
    let period = Duration::from_secs_f64(1.0 / cfg.fps);
    let mut next = Instant::now();
    let mut sequencers: HashMap<(SocketAddr, u16), Sequencer> = HashMap::new();
    let mut sacn_seq: HashMap<(SocketAddr, u16), u8> = HashMap::new();
    // sACN streams sent last frame, to send Stream_Terminated when one stops.
    let mut sacn_live: HashMap<(SocketAddr, u16), (u8, [u8; 512])> = HashMap::new();
    let mut resolved: HashMap<String, Option<SocketAddr>> = HashMap::new();
    let mut window_start = Instant::now();
    let mut window_frames = 0u64;
    let mut window_late = 0f64;

    let first_ip = match socket.local_addr().map(|a| a.ip()) {
        Ok(IpAddr::V4(ip)) => ip,
        _ => Ipv4Addr::UNSPECIFIED,
    };
    let mut sockets = Sockets {
        ip: first_ip,
        sacn: sacn_socket(first_ip)
            .or_else(|_| sacn_socket(Ipv4Addr::UNSPECIFIED))
            .expect("bind a UDP socket for sACN"),
        artnet: socket,
    };
    // Interface setting we last acted on, and when a failed one was tried.
    let mut wanted_iface: Option<Option<String>> = None;
    let mut retry_at = Instant::now();
    let mut iface_error: Option<String> = None;

    loop {
        let late = Instant::now().saturating_duration_since(next).as_secs_f64() * 1000.0;
        window_late = window_late.max(late);

        // Render under the lock, collect packets, release.
        let (packets, source_name, iface) = {
            let mut e = engine.lock().unwrap();
            let frame = e.frame();
            let o = &e.show.output;
            let mut out = Vec::new();
            if o.artnet_enabled {
                for route in o.artnet.iter().filter(|r| r.enabled) {
                    let dest = cfg
                        .destination_override
                        .as_deref()
                        .unwrap_or(&route.destination);
                    let addr = *resolved.entry(dest.to_string()).or_insert_with(|| {
                        let a = resolve(dest);
                        if a.is_none() {
                            tracing::warn!("cannot resolve Art-Net destination {dest:?}");
                        }
                        a
                    });
                    if let (Some(addr), Some(buf)) = (addr, frame.universes.get(&route.universe)) {
                        out.push(Packet::ArtNet {
                            addr,
                            port_address: route.port_address,
                            buf: *buf,
                        });
                    }
                }
            }
            let mut live = HashMap::new();
            if o.sacn_enabled && !cfg.sacn_off {
                for route in o.sacn.iter().filter(|r| r.enabled) {
                    let addr = match &route.destination {
                        None => Some(SocketAddr::new(
                            pult_sacn::multicast_addr(route.sacn_universe).into(),
                            pult_sacn::PORT,
                        )),
                        Some(d) => *resolved.entry(format!("sacn:{d}")).or_insert_with(|| {
                            let a = resolve_port(d, pult_sacn::PORT);
                            if a.is_none() {
                                tracing::warn!("cannot resolve sACN destination {d:?}");
                            }
                            a
                        }),
                    };
                    if let (Some(addr), Some(buf)) = (addr, frame.universes.get(&route.universe)) {
                        live.insert((addr, route.sacn_universe), (route.priority, *buf));
                        out.push(Packet::Sacn {
                            addr,
                            universe: route.sacn_universe,
                            priority: route.priority,
                            options: 0,
                            buf: *buf,
                        });
                    }
                }
            }
            // Streams that stopped: E1.31 says send three terminated packets.
            for ((addr, universe), (priority, buf)) in &sacn_live {
                if !live.contains_key(&(*addr, *universe)) {
                    for _ in 0..3 {
                        out.push(Packet::Sacn {
                            addr: *addr,
                            universe: *universe,
                            priority: *priority,
                            options: STREAM_TERMINATED,
                            buf: *buf,
                        });
                    }
                }
            }
            sacn_live = live;
            let iface = o.interface.clone();
            let source_name = o.sacn_source_name.clone();
            e.last_frame = Some(frame);
            (out, source_name, iface)
        };

        // Follow the interface setting (command line wins). A failed one is
        // retried every few seconds, in case the interface comes up later.
        let wanted = match cfg.interface_override {
            Some(ip) => Some(ip.to_string()),
            None => iface,
        };
        if wanted_iface.as_ref() != Some(&wanted)
            || (iface_error.is_some() && Instant::now() >= retry_at)
        {
            let target = match &wanted {
                None => Ok(Ipv4Addr::UNSPECIFIED),
                Some(s) => s
                    .parse::<Ipv4Addr>()
                    .map_err(|_| format!("{s:?} is not an IPv4 address")),
            };
            let result = target.and_then(|ip| {
                if ip == sockets.ip {
                    return Ok(());
                }
                let new =
                    Sockets::bind(ip).map_err(|err| format!("cannot send from {ip}: {err}"))?;
                tracing::info!("output now sends from {ip}");
                sockets = new;
                Ok(())
            });
            iface_error = match result {
                Ok(()) => None,
                Err(msg) => {
                    if iface_error.as_ref() != Some(&msg) {
                        tracing::warn!("{msg}; using the OS default interface");
                    }
                    if !sockets.ip.is_unspecified() {
                        if let Ok(s) = Sockets::bind(Ipv4Addr::UNSPECIFIED) {
                            sockets = s;
                        }
                    }
                    retry_at = Instant::now() + Duration::from_secs(5);
                    Some(msg)
                }
            };
            wanted_iface = Some(wanted);
            let mut e = engine.lock().unwrap();
            e.stats.interface = sockets.ip.to_string();
            e.stats.interface_error = iface_error.clone();
            e.stats.artnet_source_port = sockets.artnet.local_addr().map(|a| a.port()).unwrap_or(0);
        }

        let mut sent = 0;
        let mut errors = 0;
        for p in packets {
            let (sock, addr, bytes) = match p {
                Packet::ArtNet {
                    addr,
                    port_address,
                    buf,
                } => {
                    let seq = sequencers
                        .entry((addr, port_address))
                        .or_default()
                        .advance();
                    (&sockets.artnet, addr, art_dmx(port_address, seq, 0, &buf))
                }
                Packet::Sacn {
                    addr,
                    universe,
                    priority,
                    options,
                    buf,
                } => {
                    // sACN sequence numbers run 0-255 and wrap.
                    let seq = sacn_seq.entry((addr, universe)).or_insert(0);
                    *seq = seq.wrapping_add(1);
                    let bytes = pult_sacn::data_packet(&pult_sacn::DataPacket {
                        cid: cfg.sacn_cid,
                        source_name: &source_name,
                        priority,
                        sequence: *seq,
                        options,
                        universe,
                        data: &buf,
                    });
                    (&sockets.sacn, addr, bytes)
                }
            };
            match sock.send_to(&bytes, addr) {
                Ok(_) => sent += 1,
                Err(err) => {
                    errors += 1;
                    tracing::debug!("send to {addr} failed: {err}");
                }
            }
        }

        window_frames += 1;
        {
            let mut e = engine.lock().unwrap();
            e.stats.frames += 1;
            e.stats.packets_sent += sent;
            e.stats.send_errors += errors;
            let span = window_start.elapsed().as_secs_f64();
            if span >= 1.0 {
                e.stats.fps = window_frames as f64 / span;
                e.stats.max_late_ms = window_late;
                window_start = Instant::now();
                window_frames = 0;
                window_late = 0.0;
            }
        }

        next += period;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else if now - next > period * 4 {
            // Badly behind (machine suspended?): resync instead of bursting.
            next = now;
        }
    }
}

/// "1.2.3.4" or "host:port"; port defaults to 6454.
fn resolve(dest: &str) -> Option<SocketAddr> {
    resolve_port(dest, PORT)
}

fn resolve_port(dest: &str, port: u16) -> Option<SocketAddr> {
    if let Ok(ip) = dest.parse::<IpAddr>() {
        return Some(SocketAddr::new(ip, port));
    }
    match dest.to_socket_addrs() {
        Ok(mut a) => a.next(),
        Err(_) => (dest, port).to_socket_addrs().ok()?.next(),
    }
}

/// A stable sACN CID for this machine: hashed from /etc/machine-id (or the
/// hostname), so receivers see the same source after a restart.
pub fn machine_cid() -> [u8; 16] {
    let seed = std::fs::read_to_string("/etc/machine-id")
        .or_else(|_| std::fs::read_to_string("/etc/hostname"))
        .unwrap_or_else(|_| "pult".into());
    let mut cid = [0u8; 16];
    for (i, chunk) in cid.chunks_mut(8).enumerate() {
        // FNV-1a: fixed algorithm, so the CID survives compiler upgrades.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in format!("pult-sacn/{i}/{}", seed.trim()).bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        chunk.copy_from_slice(&h.to_be_bytes());
    }
    cid[6] = (cid[6] & 0x0f) | 0x50; // shaped like a v5 UUID
    cid[8] = (cid[8] & 0x3f) | 0x80;
    cid
}

/// "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx".
pub fn uuid_string(b: &[u8; 16]) -> String {
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// Binds the Art-Net socket. Prefers UDP 6454 (some nodes expect it as the
/// source port, and ArtPoll arrives there); falls back to an ephemeral port
/// if 6454 is taken, e.g. by backdrop on the same machine.
pub fn bind_socket(bind_ip: Ipv4Addr) -> std::io::Result<(UdpSocket, bool)> {
    let (sock, on_6454) = match UdpSocket::bind((bind_ip, PORT)) {
        Ok(s) => (s, true),
        Err(err) => {
            tracing::warn!("UDP {PORT} unavailable ({err}); sending from an ephemeral port, ArtPoll replies off");
            (UdpSocket::bind((bind_ip, 0))?, false)
        }
    };
    sock.set_broadcast(true)?;
    Ok((sock, on_6454))
}

/// Answers ArtPoll so Art-Net tools can see Pult on the network.
pub fn spawn_poll_responder(engine: Shared, socket: UdpSocket) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("pult-artpoll".into())
        .spawn(move || {
            let mut buf = [0u8; 1024];
            loop {
                let Ok((n, from)) = socket.recv_from(&mut buf) else {
                    continue;
                };
                if opcode(&buf[..n]) != Some(OP_POLL) {
                    continue;
                }
                let ports: Vec<u16> = engine
                    .lock()
                    .unwrap()
                    .show
                    .output
                    .artnet
                    .iter()
                    .map(|r| r.port_address)
                    .collect();
                let ip = local_ip_towards(from.ip()).unwrap_or([0, 0, 0, 0]);
                // One reply per port: ports in one reply must share net/sub-net.
                for (i, pa) in ports.iter().enumerate().take(255) {
                    let reply = art_poll_reply(&PollReplyInfo {
                        ip,
                        short_name: "Pult".into(),
                        long_name: format!("Pult lighting engine {}", env!("CARGO_PKG_VERSION")),
                        node_report: "#0001 [0000] Pult running".into(),
                        port_addresses: vec![*pa],
                        bind_index: (i + 1) as u8,
                        mac: [0; 6],
                    });
                    let _ = socket.send_to(&reply, SocketAddr::new(from.ip(), PORT));
                }
            }
        })
        .expect("spawn artpoll thread")
}

fn local_ip_towards(peer: IpAddr) -> Option<[u8; 4]> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect(SocketAddr::new(peer, PORT)).ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(v4) => Some(v4.octets()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use pult_core::sample::sample_show;
    use pult_core::showfile::ShowStore;
    use std::sync::{Arc, Mutex};

    #[test]
    fn loop_sends_artdmx_continuously() {
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut show = sample_show();
        show.output.artnet[0].destination = rx.local_addr().unwrap().to_string();
        show.output.artnet[0].port_address = 3;
        let engine: Shared = Arc::new(Mutex::new(Engine::new(
            show,
            ShowStore::new("/nonexistent"),
            None,
        )));
        {
            let mut e = engine.lock().unwrap();
            e.state.select(vec![1]);
            let show = e.show.clone();
            e.state
                .set_attribute(&show, pult_core::Attribute::Dimmer, 1.0)
                .unwrap();
        }
        let tx = UdpSocket::bind("127.0.0.1:0").unwrap();
        spawn_output(
            engine.clone(),
            tx,
            OutputConfig {
                fps: 44.0,
                destination_override: None,
                interface_override: Some(Ipv4Addr::LOCALHOST),
                sacn_off: true,
                sacn_cid: [0; 16],
            },
        );

        let mut buf = [0u8; 600];
        let mut seqs = vec![];
        for _ in 0..5 {
            let n = rx.recv(&mut buf).unwrap();
            let p = pult_artnet::parse_art_dmx(&buf[..n]).unwrap();
            assert_eq!(p.port_address, 3);
            assert_eq!(p.data.len(), 512);
            assert_eq!(p.data[0], 255);
            seqs.push(p.sequence);
        }
        assert_eq!(seqs, vec![1, 2, 3, 4, 5]);
    }
}

#[cfg(test)]
mod sacn_tests {
    use super::*;
    use crate::engine::Engine;
    use pult_core::sample::sample_show;
    use pult_core::showfile::ShowStore;
    use pult_core::SacnRoute;
    use std::sync::{Arc, Mutex};

    #[test]
    fn loop_sends_sacn_unicast() {
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut show = sample_show();
        show.output.artnet.clear();
        show.output.sacn.push(SacnRoute {
            universe: 1,
            sacn_universe: 7,
            destination: Some(rx.local_addr().unwrap().to_string()),
            priority: 120,
            enabled: true,
        });
        let engine: Shared = Arc::new(Mutex::new(Engine::new(
            show,
            ShowStore::new("/nonexistent"),
            None,
        )));
        {
            let mut e = engine.lock().unwrap();
            e.state.select(vec![2]);
            let show = e.show.clone();
            e.state
                .set_attribute(&show, pult_core::Attribute::Dimmer, 1.0)
                .unwrap();
        }
        spawn_output(
            engine,
            UdpSocket::bind("127.0.0.1:0").unwrap(),
            OutputConfig {
                fps: 44.0,
                destination_override: None,
                interface_override: Some(Ipv4Addr::LOCALHOST),
                sacn_off: false,
                sacn_cid: machine_cid(),
            },
        );
        let mut buf = [0u8; 700];
        let mut seqs = vec![];
        for _ in 0..3 {
            let n = rx.recv(&mut buf).unwrap();
            let (universe, seq, data) = pult_sacn::parse_data_packet(&buf[..n]).unwrap();
            assert_eq!(universe, 7);
            assert_eq!(buf[108], 120);
            assert_eq!(data[1], 255);
            seqs.push(seq);
        }
        assert_eq!(seqs, vec![1, 2, 3]);
    }

    fn engine_with(show: pult_core::Show) -> Shared {
        let engine: Shared = Arc::new(Mutex::new(Engine::new(
            show,
            ShowStore::new("/nonexistent"),
            None,
        )));
        {
            let mut e = engine.lock().unwrap();
            e.state.select(vec![1]);
            let show = e.show.clone();
            e.state
                .set_attribute(&show, pult_core::Attribute::Dimmer, 1.0)
                .unwrap();
        }
        engine
    }

    fn cfg(interface: Option<Ipv4Addr>) -> OutputConfig {
        OutputConfig {
            fps: 44.0,
            destination_override: None,
            interface_override: interface,
            sacn_off: false,
            sacn_cid: machine_cid(),
        }
    }

    /// Reads until `pred` holds or the socket times out.
    fn wait_for(rx: &UdpSocket, mut pred: impl FnMut(&[u8]) -> bool) -> bool {
        let mut buf = [0u8; 700];
        for _ in 0..500 {
            match rx.recv(&mut buf) {
                Ok(n) if pred(&buf[..n]) => return true,
                Ok(_) => {}
                Err(_) => return false,
            }
        }
        false
    }

    #[test]
    fn switches_stop_output_and_sacn_says_goodbye() {
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(Duration::from_millis(500)))
            .unwrap();
        let dest = rx.local_addr().unwrap().to_string();
        let mut show = sample_show();
        show.output.artnet[0].destination = dest.clone();
        show.output.sacn_source_name = "Club Desk".into();
        show.output.sacn.push(SacnRoute {
            universe: 1,
            sacn_universe: 9,
            destination: Some(dest),
            priority: 100,
            enabled: true,
        });
        let engine = engine_with(show);
        let tx = UdpSocket::bind("127.0.0.1:0").unwrap();
        spawn_output(engine.clone(), tx, cfg(Some(Ipv4Addr::LOCALHOST)));

        let is_sacn = |b: &[u8]| pult_sacn::parse_data_packet(b).is_some();
        let is_artnet = |b: &[u8]| pult_artnet::parse_art_dmx(b).is_some();
        assert!(wait_for(&rx, |b| is_sacn(b) && &b[44..53] == b"Club Desk"));
        assert!(wait_for(&rx, is_artnet));

        // Turning sACN off: three terminated packets, then only Art-Net.
        engine.lock().unwrap().show.output.sacn_enabled = false;
        let mut terminated = 0;
        assert!(wait_for(&rx, |b| {
            if is_sacn(b) && b[112] & STREAM_TERMINATED != 0 {
                terminated += 1;
            }
            terminated == 3
        }));
        let mut sacn_after = 0;
        let mut artnet_after = 0;
        for _ in 0..20 {
            wait_for(&rx, |b| {
                if is_sacn(b) {
                    sacn_after += 1;
                }
                if is_artnet(b) {
                    artnet_after += 1;
                }
                true
            });
        }
        assert_eq!(sacn_after, 0);
        assert!(artnet_after > 10);

        // A disabled route sends nothing.
        engine.lock().unwrap().show.output.artnet[0].enabled = false;
        std::thread::sleep(Duration::from_millis(100));
        while rx.recv(&mut [0u8; 700]).is_ok() {}
        assert!(!wait_for(&rx, |_| true));
    }

    #[test]
    fn unknown_interface_falls_back_and_reports() {
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut show = sample_show();
        show.output.artnet[0].destination = rx.local_addr().unwrap().to_string();
        show.output.interface = Some("10.255.255.254".into());
        let engine = engine_with(show);
        spawn_output(
            engine.clone(),
            UdpSocket::bind("127.0.0.1:0").unwrap(),
            cfg(None),
        );
        assert!(wait_for(&rx, |b| pult_artnet::parse_art_dmx(b).is_some()));
        let e = engine.lock().unwrap();
        assert!(e.stats.interface_error.is_some());
        assert_eq!(e.stats.interface, "0.0.0.0");
    }

    #[test]
    fn interfaces_include_loopback() {
        assert!(interfaces().iter().any(|i| i["ip"] == "127.0.0.1"));
        assert_eq!(uuid_string(&[0xab; 16]).len(), 36);
    }

    #[test]
    fn cid_is_stable() {
        assert_eq!(machine_cid(), machine_cid());
    }
}
