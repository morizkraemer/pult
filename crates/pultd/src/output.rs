//! The fixed-rate output loop, Art-Net and sACN sockets.
//!
//! Two OS threads. The render thread locks the engine, renders a frame and
//! publishes a copy of it (universes plus output settings). The send thread
//! never waits for the engine: every period it sends the latest published
//! frame, so a slow command, a stuck lock or a crashed engine can only make
//! the stage hold its last look, never go dark or stutter. Every routed
//! universe is sent every frame, which doubles as the Art-Net keep-alive
//! (backdrop drops to neutral 3 s after Art-Net stops).

use crate::engine::Shared;
use pult_artnet::{art_dmx, art_poll_reply, opcode, PollReplyInfo, Sequencer, OP_POLL, PORT};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct OutputConfig {
    pub fps: f64,
    /// Command line: every Art-Net route goes here (`--artnet-dest`).
    pub destination_override: Option<String>,
    /// Command line: send from this IPv4, whatever the show says (`--artnet-bind`).
    pub interface_override: Option<Ipv4Addr>,
    /// Port ArtPoll is listened for on (6454; tests use another).
    pub poll_port: u16,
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
/// when the show's interface or ArtPoll setting changes.
struct Sockets {
    ip: Ipv4Addr,
    /// Ephemeral port: sending never blocks UDP 6454 for other software
    /// on the same machine (Capture, a visualiser, a second console).
    artnet: UdpSocket,
    sacn: UdpSocket,
    /// UDP 6454 (shared with SO_REUSEADDR/SO_REUSEPORT), only while ArtPoll
    /// replies are on. Art-Net is then sent from it, as the spec prefers.
    poll: Option<UdpSocket>,
    poll_error: Option<String>,
}

impl Sockets {
    fn bind(ip: Ipv4Addr, artpoll: bool, poll_port: u16) -> std::io::Result<Sockets> {
        let artnet = UdpSocket::bind((ip, 0))?;
        artnet.set_broadcast(true)?;
        let (poll, poll_error) = if artpoll {
            match bind_shared(ip, poll_port) {
                Ok(s) => (Some(s), None),
                Err(err) => {
                    let msg = format!("cannot listen for ArtPoll on UDP {poll_port}: {err}");
                    tracing::warn!("{msg}");
                    (None, Some(msg))
                }
            }
        } else {
            (None, None)
        };
        Ok(Sockets {
            ip,
            artnet,
            sacn: sacn_socket(ip)?,
            poll,
            poll_error,
        })
    }

    fn artnet_sender(&self) -> &UdpSocket {
        self.poll.as_ref().unwrap_or(&self.artnet)
    }
}

/// Binds a UDP port other programs may bind too (SO_REUSEADDR and, where
/// there is one, SO_REUSEPORT). Non-blocking, broadcast allowed.
pub fn bind_shared(ip: Ipv4Addr, port: u16) -> std::io::Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    #[cfg(unix)]
    s.set_reuse_port(true)?;
    s.set_broadcast(true)?;
    s.set_nonblocking(true)?;
    s.bind(&SocketAddr::new(ip.into(), port).into())?;
    Ok(s.into())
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

/// What the render thread hands the send thread.
struct Published {
    universes: std::collections::BTreeMap<u16, pult_core::Universe>,
    output: pult_core::OutputConfig,
    /// The output switch; false sends nothing.
    on: bool,
    at: Instant,
}

type Slot = Arc<Mutex<Option<Arc<Published>>>>;

/// Every rendered frame for open 3D windows (`/frames`), packed once for all
/// of them: its time in seconds (f64), then number (u16) and 512 values of
/// each universe, little endian. A window that falls behind loses the oldest.
pub type Frames = tokio::sync::broadcast::Sender<axum::body::Bytes>;

/// Frames kept for a 3D window that falls behind.
pub const FRAMES_KEPT: usize = 8;

fn pack(time: f64, universes: &std::collections::BTreeMap<u16, pult_core::Universe>) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + universes.len() * 514);
    out.extend_from_slice(&time.to_le_bytes());
    for (n, values) in universes {
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(values);
    }
    out
}

/// Counters the send thread adds to the engine's stats when it can get the
/// lock without waiting.
#[derive(Default)]
struct PendingStats {
    frames: u64,
    sent: u64,
    errors: u64,
    rate: Option<(f64, f64)>,
    socket: Option<SocketStats>,
}

struct SocketStats {
    interface: String,
    interface_error: Option<String>,
    artnet_source_port: u16,
    artpoll_listening: bool,
    artpoll_error: Option<String>,
}

pub fn spawn_output(
    engine: Shared,
    cfg: OutputConfig,
    frames: Frames,
) -> std::thread::JoinHandle<()> {
    let slot: Slot = Default::default();
    let period = Duration::from_secs_f64(1.0 / cfg.fps);
    {
        let (engine, slot) = (engine.clone(), slot.clone());
        std::thread::Builder::new()
            .name("pult-render".into())
            .spawn(move || render_loop(engine, slot, period, frames))
            .expect("spawn render thread");
    }
    std::thread::Builder::new()
        .name("pult-output".into())
        .spawn(move || output_loop(engine, slot, cfg))
        .expect("spawn output thread")
}

/// Renders at the output rate and publishes each frame. `Engine::frame`
/// already survives a panicking render; the outer catch is for anything
/// else, so this thread never dies.
fn render_loop(engine: Shared, slot: Slot, period: Duration, frames: Frames) {
    let start = Instant::now();
    let mut next = start;
    loop {
        let published = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut e = crate::engine::lock(&engine);
            let frame = e.frame();
            let p = Published {
                universes: frame.universes.clone(),
                output: e.show.output.clone(),
                on: e.station.output.enabled,
                at: Instant::now(),
            };
            e.last_frame = Some(frame);
            p
        }));
        match published {
            Ok(p) => {
                let p = Arc::new(p);
                *slot.lock().unwrap_or_else(|p| p.into_inner()) = Some(p.clone());
                // After the lamps' copy; nothing to do while no 3D is open.
                if frames.receiver_count() > 0 {
                    // The time it was due, so an uneven render doesn't show.
                    let time = next.duration_since(start).as_secs_f64();
                    let _ = frames.send(pack(time, &p.universes).into());
                }
            }
            Err(_) => tracing::error!("render thread caught a panic; output holds the last frame"),
        }
        next += period;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else if now - next > period * 4 {
            next = now;
        }
    }
}

fn output_loop(engine: Shared, slot: Slot, cfg: OutputConfig) {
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

    let mut sockets = Sockets::bind(Ipv4Addr::UNSPECIFIED, false, cfg.poll_port)
        .expect("bind UDP sockets for output");
    // (interface, ArtPoll) setting we last acted on; a failed interface is
    // retried every few seconds, in case it comes up later.
    let mut bound_for: Option<(Option<String>, bool)> = None;
    let mut retry_at = Instant::now();
    let mut iface_error: Option<String> = None;
    let mut pending = PendingStats::default();
    let mut stalled_logged = false;

    loop {
        let late = Instant::now().saturating_duration_since(next).as_secs_f64() * 1000.0;
        window_late = window_late.max(late);

        // The latest frame the render thread published; nothing is sent
        // before the first one.
        let latest = slot.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let Some(frame) = latest else {
            std::thread::sleep(period / 4);
            next = Instant::now();
            continue;
        };
        let stalled = frame.at.elapsed().as_secs_f64();
        if stalled > 1.0 && !stalled_logged {
            tracing::error!("engine has not rendered for {stalled:.1} s; holding the last frame");
            stalled_logged = true;
        } else if stalled < 0.5 {
            stalled_logged = false;
        }

        // Collect packets from the published copy.
        let (packets, source_name, iface, artpoll, ports) = {
            let o = &frame.output;
            let mut out = Vec::new();
            if o.artnet_enabled && frame.on {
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
            if o.sacn_enabled && !cfg.sacn_off && frame.on {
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
            let artpoll = o.artpoll_reply;
            let ports: Vec<u16> = if o.artnet_enabled {
                o.artnet
                    .iter()
                    .filter(|r| r.enabled)
                    .map(|r| r.port_address)
                    .collect()
            } else {
                vec![]
            };
            (out, source_name, iface, artpoll, ports)
        };

        // Follow the interface and ArtPoll settings (command line wins).
        let wanted = (
            cfg.interface_override.map(|ip| ip.to_string()).or(iface),
            artpoll,
        );
        if bound_for.as_ref() != Some(&wanted)
            || (iface_error.is_some() && Instant::now() >= retry_at)
        {
            let target = match &wanted.0 {
                None => Ok(Ipv4Addr::UNSPECIFIED),
                Some(s) => s
                    .parse::<Ipv4Addr>()
                    .map_err(|_| format!("{s:?} is not an IPv4 address")),
            };
            // Free UDP 6454 before binding it again.
            sockets.poll = None;
            let result = target.and_then(|ip| {
                Sockets::bind(ip, artpoll, cfg.poll_port)
                    .map_err(|err| format!("cannot send from {ip}: {err}"))
            });
            iface_error = match result {
                Ok(new) => {
                    if new.ip != sockets.ip {
                        tracing::info!("output now sends from {}", new.ip);
                    }
                    sockets = new;
                    None
                }
                Err(msg) => {
                    if iface_error.as_ref() != Some(&msg) {
                        tracing::warn!("{msg}; using the OS default interface");
                    }
                    if let Ok(s) = Sockets::bind(Ipv4Addr::UNSPECIFIED, artpoll, cfg.poll_port) {
                        sockets = s;
                    }
                    retry_at = Instant::now() + Duration::from_secs(5);
                    Some(msg)
                }
            };
            bound_for = Some(wanted);
            pending.socket = Some(SocketStats {
                interface: sockets.ip.to_string(),
                interface_error: iface_error.clone(),
                artnet_source_port: sockets
                    .artnet_sender()
                    .local_addr()
                    .map(|a| a.port())
                    .unwrap_or(0),
                artpoll_listening: sockets.poll.is_some(),
                artpoll_error: sockets.poll_error.clone(),
            });
        }
        if let Some(poll) = &sockets.poll {
            answer_polls(poll, &ports, cfg.poll_port);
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
                    (
                        sockets.artnet_sender(),
                        addr,
                        art_dmx(port_address, seq, 0, &buf),
                    )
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
        pending.frames += 1;
        pending.sent += sent;
        pending.errors += errors;
        let span = window_start.elapsed().as_secs_f64();
        if span >= 1.0 {
            pending.rate = Some((window_frames as f64 / span, window_late));
            window_start = Instant::now();
            window_frames = 0;
            window_late = 0.0;
        }
        // Stats are best effort: never wait for the engine to write them.
        let lock = match engine.try_lock() {
            Ok(e) => Some(e),
            Err(std::sync::TryLockError::Poisoned(p)) => Some(p.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        };
        if let Some(mut e) = lock {
            let p = std::mem::take(&mut pending);
            e.stats.frames += p.frames;
            e.stats.packets_sent += p.sent;
            e.stats.send_errors += p.errors;
            e.stats.stalled_s = if stalled > 0.5 { stalled } else { 0.0 };
            if let Some((fps, late)) = p.rate {
                e.stats.fps = fps;
                e.stats.max_late_ms = late;
            }
            if let Some(s) = p.socket {
                e.stats.interface = s.interface;
                e.stats.interface_error = s.interface_error;
                e.stats.artnet_source_port = s.artnet_source_port;
                e.stats.artpoll_listening = s.artpoll_listening;
                e.stats.artpoll_error = s.artpoll_error;
            }
        }

        next += period;
        // Phase lock to the render thread: send half a period after each
        // frame is published. Two free-running 44 Hz clocks would sooner or
        // later line up, and then a send that races the render sends one
        // frame twice and skips the next: a visible hitch in slow fades.
        if stalled < period.as_secs_f64() {
            next = frame.at + period + period / 2;
        }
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

/// Answers every ArtPoll waiting on the (non-blocking) poll socket, so
/// Art-Net tools can see Pult on the network.
fn answer_polls(socket: &UdpSocket, ports: &[u16], reply_port: u16) {
    let mut buf = [0u8; 1024];
    while let Ok((n, from)) = socket.recv_from(&mut buf) {
        if opcode(&buf[..n]) != Some(OP_POLL) {
            continue;
        }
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
            // Controllers listen on 6454; one polling from another port
            // gets the reply there too.
            let _ = socket.send_to(&reply, SocketAddr::new(from.ip(), reply_port));
            if from.port() != reply_port {
                let _ = socket.send_to(&reply, from);
            }
        }
    }
}

fn local_ip_towards(peer: IpAddr) -> Option<[u8; 4]> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect(SocketAddr::new(peer, PORT)).ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(v4) => Some(v4.octets()),
        _ => None,
    }
}

/// For tests that only look at what goes to the lamps.
#[cfg(test)]
fn no_3d() -> Frames {
    tokio::sync::broadcast::channel(FRAMES_KEPT).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use pult_core::sample::sample_show;
    use pult_core::showfile::ShowStore;
    use std::sync::{Arc, Mutex};

    #[test]
    fn output_keeps_sending_while_the_engine_is_busy() {
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut show = sample_show();
        show.output.artnet[0].destination = rx.local_addr().unwrap().to_string();
        let engine: Shared = Arc::new(Mutex::new(Engine::new(
            show,
            ShowStore::new("/nonexistent"),
            None,
        )));
        {
            let mut e = crate::engine::lock(&engine);
            e.state.select(pult_core::fids([1]));
            let show = e.show.clone();
            e.state
                .set_attribute(&show, pult_core::Attribute::Dimmer, 1.0)
                .unwrap();
        }
        spawn_output(
            engine.clone(),
            OutputConfig {
                fps: 44.0,
                destination_override: None,
                interface_override: Some(Ipv4Addr::LOCALHOST),
                poll_port: 0,
                sacn_off: true,
                sacn_cid: [0; 16],
            },
            no_3d(),
        );
        let mut buf = [0u8; 600];
        rx.recv(&mut buf).unwrap();
        // Hold the engine for half a second, like a stuck command would.
        let guard = crate::engine::lock(&engine);
        let t = Instant::now();
        let mut n = 0;
        while t.elapsed() < Duration::from_millis(500) {
            let len = rx.recv(&mut buf).unwrap();
            let p = pult_artnet::parse_art_dmx(&buf[..len]).unwrap();
            assert_eq!(p.data[0], 255, "last frame held");
            n += 1;
        }
        drop(guard);
        assert!(
            n >= 15,
            "only {n} packets in 0.5 s while the engine was locked"
        );
    }

    #[test]
    fn a_3d_window_gets_the_lamps_frames() {
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut show = sample_show();
        show.output.artnet[0].destination = rx.local_addr().unwrap().to_string();
        let universe = show.output.artnet[0].universe;
        let mut engine = Engine::new(show, ShowStore::new("/nonexistent"), None);
        engine.state.select(pult_core::fids([1]));
        let show = engine.show.clone();
        engine
            .state
            .set_attribute(&show, pult_core::Attribute::Dimmer, 1.0)
            .unwrap();
        let frames = no_3d();
        let mut window = frames.subscribe();
        spawn_output(
            Arc::new(Mutex::new(engine)),
            OutputConfig {
                fps: 40.0,
                destination_override: None,
                interface_override: Some(Ipv4Addr::LOCALHOST),
                poll_port: 0,
                sacn_off: true,
                sacn_cid: [0; 16],
            },
            frames,
        );
        let mut buf = [0u8; 600];
        let len = rx.recv(&mut buf).unwrap();
        let lamps = pult_artnet::parse_art_dmx(&buf[..len]).unwrap().data;
        let mut before = None;
        for _ in 0..4 {
            let frame = window.blocking_recv().unwrap();
            let time = f64::from_le_bytes(frame[..8].try_into().unwrap());
            if let Some(b) = before.replace(time) {
                assert!((time - b - 0.025).abs() < 1e-6, "{b} then {time}");
            }
            let at = frame[8..]
                .chunks(514)
                .find(|u| u[..2] == universe.to_le_bytes())
                .unwrap();
            assert_eq!(at[2..][..lamps.len()], lamps[..]);
        }
    }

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
            let mut e = crate::engine::lock(&engine);
            e.state.select(pult_core::fids([1]));
            let show = e.show.clone();
            e.state
                .set_attribute(&show, pult_core::Attribute::Dimmer, 1.0)
                .unwrap();
        }
        spawn_output(
            engine.clone(),
            OutputConfig {
                fps: 44.0,
                destination_override: None,
                interface_override: Some(Ipv4Addr::LOCALHOST),
                poll_port: 0,
                sacn_off: true,
                sacn_cid: [0; 16],
            },
            no_3d(),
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
            let mut e = crate::engine::lock(&engine);
            e.state.select(pult_core::fids([2]));
            let show = e.show.clone();
            e.state
                .set_attribute(&show, pult_core::Attribute::Dimmer, 1.0)
                .unwrap();
        }
        spawn_output(
            engine,
            OutputConfig {
                fps: 44.0,
                destination_override: None,
                interface_override: Some(Ipv4Addr::LOCALHOST),
                poll_port: 0,
                sacn_off: false,
                sacn_cid: machine_cid(),
            },
            no_3d(),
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
            let mut e = crate::engine::lock(&engine);
            e.state.select(pult_core::fids([1]));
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
            poll_port: 0,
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
    fn output_switch_off_sends_nothing_after_the_sacn_goodbye() {
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(Duration::from_millis(400)))
            .unwrap();
        let dest = rx.local_addr().unwrap().to_string();
        let mut show = sample_show();
        show.output.artnet[0].destination = dest.clone();
        show.output.sacn.push(SacnRoute {
            universe: 1,
            sacn_universe: 9,
            destination: Some(dest),
            priority: 100,
            enabled: true,
        });
        let engine = engine_with(show);
        // Its own folder: the switch is saved there, away from other tests.
        crate::engine::lock(&engine).store = ShowStore::new(
            std::env::temp_dir().join(format!("pultd-output-switch-{}", std::process::id())),
        );
        spawn_output(engine.clone(), cfg(Some(Ipv4Addr::LOCALHOST)), no_3d());
        let is_artnet = |b: &[u8]| pult_artnet::parse_art_dmx(b).is_some();
        assert!(wait_for(&rx, is_artnet));

        let set = |on| {
            crate::engine::lock(&engine).set_output(on);
        };
        set(false);
        let mut goodbyes = 0;
        // Reads until nothing comes any more (the socket times out).
        assert!(!wait_for(&rx, |b| {
            if pult_sacn::parse_data_packet(b).is_some() && b[112] & STREAM_TERMINATED != 0 {
                goodbyes += 1;
            }
            false
        }));
        assert_eq!(goodbyes, 3);
        assert!(!wait_for(&rx, |_| true), "nothing at all while off");
        set(true);
        assert!(wait_for(&rx, is_artnet));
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
        spawn_output(engine.clone(), cfg(Some(Ipv4Addr::LOCALHOST)), no_3d());

        let is_sacn = |b: &[u8]| pult_sacn::parse_data_packet(b).is_some();
        let is_artnet = |b: &[u8]| pult_artnet::parse_art_dmx(b).is_some();
        assert!(wait_for(&rx, |b| is_sacn(b) && &b[44..53] == b"Club Desk"));
        assert!(wait_for(&rx, is_artnet));

        // Turning sACN off: three terminated packets, then only Art-Net.
        crate::engine::lock(&engine).show.output.sacn_enabled = false;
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
        crate::engine::lock(&engine).show.output.artnet[0].enabled = false;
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
        spawn_output(engine.clone(), cfg(None), no_3d());
        assert!(wait_for(&rx, |b| pult_artnet::parse_art_dmx(b).is_some()));
        // Stats are written after the send, when the lock is free.
        for _ in 0..50 {
            if crate::engine::lock(&engine).stats.interface_error.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let e = crate::engine::lock(&engine);
        assert!(e.stats.interface_error.is_some());
        assert_eq!(e.stats.interface, "0.0.0.0");
    }

    /// The Capture case: another program owns UDP 6454 on this machine
    /// (bound without any reuse options) and Pult sends to it over
    /// localhost. With ArtPoll replies off (the default) Pult never binds
    /// 6454, so both run and the data arrives.
    #[test]
    fn another_program_can_own_6454() {
        let Ok(capture) = UdpSocket::bind(("0.0.0.0", pult_artnet::PORT)) else {
            eprintln!("UDP 6454 busy on this machine; skipping");
            return;
        };
        capture
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut show = sample_show();
        show.output.artnet[0].destination = "127.0.0.1".into();
        let engine = engine_with(show);
        let mut c = cfg(None);
        c.poll_port = pult_artnet::PORT;
        spawn_output(engine.clone(), c, no_3d());
        assert!(wait_for(&capture, |b| pult_artnet::parse_art_dmx(b)
            .is_some_and(|p| p.data[0] == 255)));
        let e = crate::engine::lock(&engine);
        assert!(!e.stats.artpoll_listening);
        assert_ne!(e.stats.artnet_source_port, pult_artnet::PORT);
    }

    #[test]
    fn artpoll_replies_when_switched_on_and_shares_the_port() {
        // A free port standing in for 6454.
        let port = UdpSocket::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        // Someone else already holds it with reuse options, like Pult would.
        let _other = bind_shared(Ipv4Addr::LOCALHOST, port).unwrap();
        let mut show = sample_show();
        show.output.artpoll_reply = true;
        show.output.artnet[0].destination = "127.0.0.1:9".into();
        show.output.artnet[0].port_address = 5;
        let engine = engine_with(show);
        let mut c = cfg(Some(Ipv4Addr::LOCALHOST));
        c.poll_port = port;
        spawn_output(engine.clone(), c, no_3d());
        std::thread::sleep(Duration::from_millis(200));
        assert!(crate::engine::lock(&engine).stats.artpoll_listening);
        assert_eq!(crate::engine::lock(&engine).stats.artnet_source_port, port);

        // Poll from our own socket; the reply comes back to it. With two
        // sockets on the port Linux picks one by source address, so try a
        // few source ports.
        let mut poll = Vec::from(&pult_artnet::ID[..]);
        poll.extend_from_slice(&OP_POLL.to_le_bytes());
        poll.extend_from_slice(&[0, 14, 0, 0]);
        let mut got = false;
        for _ in 0..40 {
            let ctl = UdpSocket::bind("127.0.0.1:0").unwrap();
            ctl.set_read_timeout(Some(Duration::from_millis(100)))
                .unwrap();
            ctl.send_to(&poll, ("127.0.0.1", port)).unwrap();
            if wait_for(&ctl, |b| opcode(b) == Some(pult_artnet::OP_POLL_REPLY)) {
                got = true;
                break;
            }
        }
        assert!(got, "no ArtPollReply");

        // Switching it off frees the port for others.
        crate::engine::lock(&engine).show.output.artpoll_reply = false;
        std::thread::sleep(Duration::from_millis(200));
        assert!(!crate::engine::lock(&engine).stats.artpoll_listening);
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
