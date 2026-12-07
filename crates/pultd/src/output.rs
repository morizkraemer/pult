//! The fixed-rate output loop and Art-Net sockets.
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
    /// Overrides every route's destination (e.g. `--artnet-dest 192.168.178.127`).
    pub destination_override: Option<String>,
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
    let mut resolved: HashMap<String, Option<SocketAddr>> = HashMap::new();
    let mut window_start = Instant::now();
    let mut window_frames = 0u64;
    let mut window_late = 0f64;

    loop {
        let late = Instant::now().saturating_duration_since(next).as_secs_f64() * 1000.0;
        window_late = window_late.max(late);

        // Render under the lock, collect packets, release.
        let packets: Vec<(SocketAddr, u16, [u8; 512])> = {
            let mut e = engine.lock().unwrap();
            let frame = e.frame();
            let mut out = Vec::new();
            for route in &e.show.output.artnet {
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
                    out.push((addr, route.port_address, *buf));
                }
            }
            e.last_frame = Some(frame);
            out
        };

        let mut sent = 0;
        let mut errors = 0;
        for (addr, port_address, buf) in packets {
            let seq = sequencers
                .entry((addr, port_address))
                .or_default()
                .advance();
            match socket.send_to(&art_dmx(port_address, seq, 0, &buf), addr) {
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
    if let Ok(ip) = dest.parse::<IpAddr>() {
        return Some(SocketAddr::new(ip, PORT));
    }
    dest.to_socket_addrs()
        .ok()?
        .next()
        .or_else(|| (dest, PORT).to_socket_addrs().ok()?.next())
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
