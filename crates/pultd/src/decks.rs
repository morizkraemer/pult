//! DJ decks: relays linkscope's feed (Pro DJ Link players, see the DJ decks
//! window) to the screens that show it. linkscope stays its own app; pultd
//! only reads it over HTTP on its own thread, with short timeouts, so a
//! linkscope that hangs or goes away never touches the engine.
//!
//! linkscope is found on the network by its mDNS announcement
//! (`_linkscope._tcp`), or at the address typed in the DJ decks window settings (show
//! setting `ui.linkscope`, "host:port"). pultd connects only while a screen
//! has a DJ decks window open (`decks_watch`).

use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

pub const SERVICE: &str = "_linkscope._tcp.local.";
/// Feed messages to screens at most this often; the window moves the
/// playheads on its own between them.
const SEND_EVERY: Duration = Duration::from_millis(50);
/// linkscope only sends on change, so a quiet feed is normal: reconnect
/// (cheap, it sends the whole state first) to notice a host that vanished.
const QUIET_RECONNECT: Duration = Duration::from_secs(15);
const ASSET_CACHE: usize = 24;

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct DecksStatus {
    /// searching | connecting | connected | error
    pub state: &'static str,
    /// "host:port" being read.
    pub address: Option<String>,
    /// Name it announced itself with (mDNS), else None.
    pub host: Option<String>,
    /// The address was typed (the DJ decks window settings), not found.
    pub typed: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
struct Found {
    host: String,
    addr: SocketAddr,
    events: String,
    assets: String,
}

pub struct Decks {
    pub tx: broadcast::Sender<String>,
    watchers: AtomicUsize,
    /// The last message sent, for a screen that starts watching.
    last: Mutex<Option<String>>,
    status: Mutex<DecksStatus>,
    /// linkscope's last snapshot and when it came.
    feed: Mutex<Option<(Value, Instant)>>,
    /// Where assets come from right now: (address, asset path prefix).
    source: Mutex<Option<(SocketAddr, String)>>,
    cache: Mutex<VecDeque<(String, (String, Vec<u8>))>>,
}

impl Decks {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            tx: broadcast::channel(16).0,
            watchers: AtomicUsize::new(0),
            last: Mutex::new(None),
            status: Mutex::new(DecksStatus {
                state: "searching",
                ..Default::default()
            }),
            feed: Mutex::new(None),
            source: Mutex::new(None),
            cache: Mutex::new(VecDeque::new()),
        })
    }

    pub fn watch(&self, on: bool) -> Option<String> {
        if on {
            self.watchers.fetch_add(1, Ordering::Relaxed);
            self.last.lock().unwrap().clone()
        } else {
            let _ = self
                .watchers
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1));
            None
        }
    }

    fn watched(&self) -> bool {
        self.watchers.load(Ordering::Relaxed) > 0
    }

    fn set_status(&self, s: DecksStatus) {
        let changed = {
            let mut cur = self.status.lock().unwrap();
            let changed = *cur != s;
            *cur = s;
            changed
        };
        if s_is_down(&self.status.lock().unwrap()) {
            *self.feed.lock().unwrap() = None;
        }
        if changed {
            self.send();
        }
    }

    fn set_feed(&self, feed: Value) {
        *self.feed.lock().unwrap() = Some((feed, Instant::now()));
    }

    fn send(&self) {
        let feed = self
            .feed
            .lock()
            .unwrap()
            .as_ref()
            .map(|(f, at)| aged(f, at.elapsed()));
        let msg = json!({
            "type": "decks",
            "status": *self.status.lock().unwrap(),
            "feed": feed,
        })
        .to_string();
        *self.last.lock().unwrap() = Some(msg.clone());
        let _ = self.tx.send(msg);
    }

    /// A waveform or track file (`preview|detail|track/<key>`) from linkscope,
    /// kept for the last few tracks. Blocking: call from a blocking task.
    pub fn asset(&self, path: &str) -> Result<(String, Vec<u8>), u16> {
        let (kind, key) = path.split_once('/').ok_or(404u16)?;
        let ok_key = !key.is_empty()
            && key.len() < 80
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !matches!(kind, "preview" | "detail" | "track") || !ok_key {
            return Err(404);
        }
        let (addr, prefix) = self.source.lock().unwrap().clone().ok_or(503u16)?;
        let id = format!("{addr}/{path}");
        if let Some((_, hit)) = self.cache.lock().unwrap().iter().find(|(k, _)| *k == id) {
            return Ok(hit.clone());
        }
        let got = http_get(addr, &format!("{prefix}/{path}")).map_err(|_| 502u16)?;
        if got.0 != 200 {
            return Err(if got.0 == 404 { 404 } else { 502 });
        }
        let body = (got.1, got.2);
        let mut cache = self.cache.lock().unwrap();
        cache.push_front((id, body.clone()));
        cache.truncate(ASSET_CACHE);
        Ok(body)
    }
}

/// Moves playing positions on by how long the snapshot waited here (as
/// linkscope does), so screens get where the players are now.
fn aged(feed: &Value, waited: Duration) -> Value {
    let mut f = feed.clone();
    if let Some(devs) = f.get_mut("devices").and_then(Value::as_array_mut) {
        for d in devs {
            let (Some(ms), Some(bpm), Some(tb)) = (
                d.get("positionMs").and_then(Value::as_f64),
                d.get("bpm").and_then(Value::as_f64),
                d.get("trackBpm").and_then(Value::as_f64),
            ) else {
                continue;
            };
            if d.get("playing") == Some(&Value::Bool(true)) && tb > 0.0 {
                d["positionMs"] =
                    json!((ms + waited.as_secs_f64() * 1000.0 * bpm / tb).round() as u64);
            }
        }
    }
    f
}

fn s_is_down(s: &DecksStatus) -> bool {
    s.state != "connected"
}

/// One GET, Connection: close. Returns (status, content type, body).
fn http_get(addr: SocketAddr, path: &str) -> std::io::Result<(u16, String, Vec<u8>)> {
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2))?;
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    s.set_write_timeout(Some(Duration::from_secs(2)))?;
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
    )?;
    let mut r = BufReader::new(s);
    let (code, headers) = read_head(&mut r)?;
    let mut body = Vec::new();
    match headers
        .get("content-length")
        .and_then(|v| v.parse::<usize>().ok())
    {
        Some(n) if n <= 64 << 20 => {
            body.resize(n, 0);
            r.read_exact(&mut body)?;
        }
        Some(_) => return Err(std::io::Error::other("asset too big")),
        None => {
            r.take(64 << 20).read_to_end(&mut body)?;
        }
    }
    let kind = headers
        .get("content-type")
        .cloned()
        .unwrap_or_else(|| "application/octet-stream".into());
    Ok((code, kind, body))
}

fn read_head(r: &mut impl BufRead) -> std::io::Result<(u16, HashMap<String, String>)> {
    let mut line = String::new();
    r.read_line(&mut line)?;
    let code = line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .ok_or_else(|| std::io::Error::other("not HTTP"))?;
    let mut headers = HashMap::new();
    loop {
        line.clear();
        if r.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
        if headers.len() > 64 {
            break;
        }
    }
    Ok((code, headers))
}

/// Typed address: "host:port", "host" (port 8080) or a pasted URL.
fn typed_addr(s: &str) -> Option<String> {
    let s = s.trim();
    let s = s.strip_prefix("http://").unwrap_or(s);
    let s = s.split('/').next()?.trim();
    if s.is_empty() {
        return None;
    }
    Some(if s.contains(':') {
        s.to_string()
    } else {
        format!("{s}:8080")
    })
}

pub fn spawn(engine: crate::engine::Shared, decks: Arc<Decks>) {
    std::thread::Builder::new()
        .name("decks".into())
        .spawn(move || run(engine, decks))
        .expect("decks thread");
}

/// Browses for linkscope while someone watches; the daemon is made once.
struct Browser {
    daemon: Option<mdns_sd::ServiceDaemon>,
    rx: Option<mdns_sd::Receiver<mdns_sd::ServiceEvent>>,
    found: HashMap<String, Found>,
}

impl Browser {
    fn poll(&mut self) {
        if self.rx.is_none() {
            let Ok(d) = mdns_sd::ServiceDaemon::new() else {
                return;
            };
            self.rx = d.browse(SERVICE).ok();
            self.daemon = Some(d);
        }
        let Some(rx) = &self.rx else { return };
        while let Ok(ev) = rx.try_recv() {
            match ev {
                mdns_sd::ServiceEvent::ServiceResolved(s) => {
                    let Some(ip) = s.get_addresses_v4().into_iter().next() else {
                        continue;
                    };
                    let host = s
                        .get_property_val_str("name")
                        .map(str::to_string)
                        .unwrap_or_else(|| {
                            s.get_hostname()
                                .trim_end_matches('.')
                                .trim_end_matches(".local")
                                .to_string()
                        });
                    let path = |k: &str, d: &str| {
                        s.get_property_val_str(k)
                            .filter(|p| p.starts_with('/'))
                            .unwrap_or(d)
                            .trim_end_matches('/')
                            .to_string()
                    };
                    self.found.insert(
                        s.fullname.clone(),
                        Found {
                            host,
                            addr: SocketAddr::new(ip.into(), s.get_port()),
                            events: path("events", "/events"),
                            assets: path("assets", "/asset"),
                        },
                    );
                }
                mdns_sd::ServiceEvent::ServiceRemoved(_, full) => {
                    self.found.remove(&full);
                }
                _ => {}
            }
        }
    }

    fn best(&self) -> Option<Found> {
        // Several linkscopes: take a steady one (lowest address).
        self.found.values().min_by_key(|f| f.addr).cloned()
    }
}

fn run(engine: crate::engine::Shared, decks: Arc<Decks>) {
    let mut browser = Browser {
        daemon: None,
        rx: None,
        found: HashMap::new(),
    };
    loop {
        if !decks.watched() {
            std::thread::sleep(Duration::from_millis(300));
            continue;
        }
        browser.poll();
        let typed = typed_addr(&crate::engine::lock(&engine).linkscope_address());
        let target = match &typed {
            Some(t) => match t
                .to_socket_addrs()
                .ok()
                .and_then(|mut a| a.find(SocketAddr::is_ipv4))
            {
                Some(addr) => Some(Found {
                    host: String::new(),
                    addr,
                    events: "/events".into(),
                    assets: "/asset".into(),
                }),
                None => {
                    decks.set_status(DecksStatus {
                        state: "error",
                        address: Some(t.clone()),
                        typed: true,
                        error: Some("address not found".into()),
                        ..Default::default()
                    });
                    std::thread::sleep(Duration::from_secs(2));
                    continue;
                }
            },
            None => browser.best(),
        };
        let Some(target) = target else {
            *decks.source.lock().unwrap() = None;
            decks.set_status(DecksStatus {
                state: "searching",
                ..Default::default()
            });
            std::thread::sleep(Duration::from_millis(500));
            continue;
        };
        let base = DecksStatus {
            state: "connecting",
            address: Some(target.addr.to_string()),
            host: (!target.host.is_empty()).then(|| target.host.clone()),
            typed: typed.is_some(),
            error: None,
        };
        // While retrying, keep showing the error rather than flicker.
        let keep = {
            let cur = decks.status.lock().unwrap();
            cur.state == "connected" || (cur.state == "error" && cur.address == base.address)
        };
        if !keep {
            decks.set_status(base.clone());
        }
        *decks.source.lock().unwrap() = Some((target.addr, target.assets.clone()));
        let err = read_feed(&engine, &decks, &target, &typed, &base);
        if let Some(e) = err {
            decks.set_status(DecksStatus {
                state: "error",
                error: Some(e),
                ..base
            });
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

/// Reads `/events` until it ends, goes quiet, nobody watches or the address
/// changes. Some(error) when it could not be read.
fn read_feed(
    engine: &crate::engine::Shared,
    decks: &Decks,
    target: &Found,
    typed: &Option<String>,
    base: &DecksStatus,
) -> Option<String> {
    let mut s = match TcpStream::connect_timeout(&target.addr, Duration::from_secs(2)) {
        Ok(s) => s,
        Err(e) => return Some(format!("can't connect: {e}")),
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    if write!(
        s,
        "GET {} HTTP/1.1\r\nHost: {}\r\nAccept: text/event-stream\r\n\r\n",
        target.events, target.addr
    )
    .is_err()
    {
        return Some("can't send".into());
    }
    let mut r = BufReader::new(s);
    match read_head(&mut r) {
        Ok((200, _)) => {}
        Ok((code, _)) => return Some(format!("linkscope answered {code}")),
        Err(e) => return Some(format!("no answer: {e}")),
    }
    let _ = r.get_ref().set_read_timeout(Some(SEND_EVERY));
    let mut line = Vec::new();
    let (mut last_data, mut last_sent) = (Instant::now(), Instant::now() - SEND_EVERY);
    let mut pending = false;
    let mut checked = Instant::now();
    loop {
        match r.read_until(b'\n', &mut line) {
            Ok(0) => return None, // linkscope closed it: reconnect
            Ok(_) => {
                if let Some(data) = line.strip_prefix(b"data:") {
                    if let Ok(v) = serde_json::from_slice::<Value>(data.trim_ascii()) {
                        decks.set_feed(v);
                        pending = true;
                        last_data = Instant::now();
                    }
                }
                line.clear();
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Some(format!("feed broke: {e}")),
        }
        if line.len() > 4 << 20 {
            return Some("feed line too long".into());
        }
        if pending && last_sent.elapsed() >= SEND_EVERY {
            pending = false;
            last_sent = Instant::now();
            let connected = DecksStatus {
                state: "connected",
                ..base.clone()
            };
            if *decks.status.lock().unwrap() != connected {
                *decks.status.lock().unwrap() = connected;
            }
            decks.send();
        }
        if last_data.elapsed() > QUIET_RECONNECT {
            return None;
        }
        if checked.elapsed() > Duration::from_millis(500) {
            checked = Instant::now();
            if !decks.watched() {
                return None;
            }
            if typed_addr(&crate::engine::lock(engine).linkscope_address()) != *typed {
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn positions_move_on_while_waiting() {
        let f = json!({"devices": [
            {"positionMs": 1000, "bpm": 130.0, "trackBpm": 130.0, "playing": true},
            {"positionMs": 1000, "bpm": 130.0, "trackBpm": 130.0, "playing": false},
        ]});
        let a = aged(&f, Duration::from_millis(40));
        assert_eq!(a["devices"][0]["positionMs"], 1040);
        assert_eq!(a["devices"][1]["positionMs"], 1000);
    }

    #[test]
    fn typed_addresses() {
        assert_eq!(typed_addr(""), None);
        assert_eq!(typed_addr(" 192.168.1.2 "), Some("192.168.1.2:8080".into()));
        assert_eq!(
            typed_addr("http://dj.local:9000/"),
            Some("dj.local:9000".into())
        );
    }

    /// A fake linkscope: the feed reaches watchers, assets are relayed and
    /// cached, nothing is read while nobody watches.
    #[test]
    fn relays_a_linkscope_feed() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let h = h.clone();
                std::thread::spawn(move || {
                    let mut s = s;
                    let mut req = String::new();
                    BufReader::new(s.try_clone().unwrap())
                        .read_line(&mut req)
                        .unwrap();
                    if req.contains("/events") {
                        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n")
                            .unwrap();
                        s.write_all(b"data: {\"devices\":[{\"number\":1,\"bpm\":127.5}]}\n\n")
                            .unwrap();
                        std::thread::sleep(Duration::from_secs(5));
                    } else if req.contains("/asset/detail/1-usb-5") {
                        h.fetch_add(1, Ordering::Relaxed);
                        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 4\r\nConnection: close\r\n\r\n\x10\x20\x30\x40").unwrap();
                    } else {
                        s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
                            .unwrap();
                    }
                });
            }
        });
        let dir = std::env::temp_dir().join(format!("pultd-decks-{}", std::process::id()));
        let mut e = crate::engine::Engine::new(
            pult_core::sample::sample_show(),
            pult_core::showfile::ShowStore::new(dir),
            None,
        );
        e.show
            .ui
            .insert("linkscope".into(), json!(format!("127.0.0.1:{port}")));
        let engine: crate::engine::Shared = Arc::new(Mutex::new(e));
        let decks = Decks::new();
        let mut rx = decks.tx.subscribe();
        spawn(engine, decks.clone());
        std::thread::sleep(Duration::from_millis(400));
        assert!(rx.try_recv().is_err(), "nothing read while nobody watches");
        decks.watch(true);
        let deadline = Instant::now() + Duration::from_secs(3);
        let msg = loop {
            if let Ok(m) = rx.try_recv() {
                let v: Value = serde_json::from_str(&m).unwrap();
                if v["status"]["state"] == "connected" {
                    break v;
                }
            }
            assert!(Instant::now() < deadline, "no feed");
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(msg["feed"]["devices"][0]["bpm"], 127.5);
        assert_eq!(msg["status"]["typed"], true);
        assert!(
            decks.watch(true).is_some(),
            "a new watcher gets the last message"
        );
        let a = decks.asset("detail/1-usb-5").unwrap();
        assert_eq!(a.1, vec![0x10, 0x20, 0x30, 0x40]);
        decks.asset("detail/1-usb-5").unwrap();
        assert_eq!(
            hits.load(Ordering::Relaxed),
            1,
            "second read from the cache"
        );
        assert_eq!(decks.asset("detail/../x").unwrap_err(), 404);
        assert_eq!(decks.asset("detail/2-usb-9").unwrap_err(), 404);
    }
}
