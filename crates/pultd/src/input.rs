//! Controller input I/O: MIDI in and out (midir; ports are found and
//! reconnected every two seconds, so controllers can be plugged in while
//! Pult runs), USB HID controllers bridged to MIDI (see [`crate::hid`]),
//! Art-Net and sACN as DMX input, controllers a screen reads in the
//! browser (Web MIDI, WebHID) and forwards, and the worker that feeds
//! it all into the engine. What a control does lives in
//! [`pult_core::input`].

use crate::engine::Shared;
use pult_core::input::{Feedback, InputEvent};
use serde::Serialize;
use std::collections::HashMap;
use std::net::{Ipv4Addr, UdpSocket};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

/// A MIDI port the scanner found.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MidiPort {
    pub name: String,
    pub input: bool,
    pub output: bool,
    /// "midi", or "hid" for a USB HID device bridged to MIDI.
    pub kind: &'static str,
    /// Read by a screen's browser and forwarded, not by this machine.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub remote: bool,
}

/// Where feedback for a device goes.
enum Out {
    Midi(midir::MidiOutputConnection),
    /// MIDI feedback for a bridged HID device's thread.
    Hid(Sender<Vec<u8>>),
}

/// A device a screen reads in its browser: feedback goes back to that
/// screen as `{type: "midi_out"}`, or for a HID device through its bridge
/// as `{type: "hid_out"}` with the whole output report.
struct RemoteOut {
    client: u64,
    send: tokio::sync::mpsc::UnboundedSender<serde_json::Value>,
    bridge: Option<Box<dyn crate::hid::Bridge>>,
}

/// One device name: this machine's port, a screen's, or both. A screen
/// that forwards a device wins: this machine's copy is ignored meanwhile,
/// so nothing acts twice when pultd and the browser run on one computer.
#[derive(Default)]
struct Port {
    local: Option<Out>,
    remote: Option<RemoteOut>,
}

enum Msg {
    /// Device, bytes, from a screen.
    Midi(String, Vec<u8>, bool),
    Dmx(&'static str, u16, Vec<u8>),
}

type Outputs = Arc<Mutex<HashMap<String, Port>>>;

/// For screens forwarding controllers (set once in [`spawn`]).
static INPUT: OnceLock<(Shared, Sender<Msg>, Outputs)> = OnceLock::new();

const TICK: Duration = Duration::from_millis(20);
const CLIENT: &str = "Pult";

pub fn spawn(engine: Shared, events: broadcast::Sender<String>) {
    let (tx, rx) = mpsc::channel::<Msg>();
    let outputs: Outputs = Arc::default();
    let _ = INPUT.set((engine.clone(), tx.clone(), outputs.clone()));
    {
        let (engine, tx, outputs) = (engine.clone(), tx.clone(), outputs.clone());
        std::thread::Builder::new()
            .name("midi".into())
            .spawn(move || midi_scanner(engine, tx, outputs))
            .expect("spawn midi thread");
    }
    {
        let (engine, tx, outputs) = (engine.clone(), tx.clone(), outputs.clone());
        std::thread::Builder::new()
            .name("hid".into())
            .spawn(move || hid_scanner(engine, tx, outputs))
            .expect("spawn hid thread");
    }
    {
        let engine = engine.clone();
        std::thread::Builder::new()
            .name("dmx-in".into())
            .spawn(move || dmx_input(engine, tx))
            .expect("spawn dmx input thread");
    }
    std::thread::Builder::new()
        .name("input".into())
        .spawn(move || worker(engine, rx, outputs, events))
        .expect("spawn input thread");
}

/// Applies hardware values to the engine, runs feedback and stick
/// encoders every 20 ms, and passes screen events (command keys,
/// encoders) to the UI.
fn worker(engine: Shared, rx: Receiver<Msg>, outputs: Outputs, events: broadcast::Sender<String>) {
    let mut next = Instant::now() + TICK;
    loop {
        let wait = next.saturating_duration_since(Instant::now());
        match rx.recv_timeout(wait) {
            Ok(msg) => {
                let mut e = crate::engine::lock(&engine);
                match msg {
                    Msg::Midi(device, bytes, remote) => {
                        let forwarded = !remote
                            && outputs
                                .lock()
                                .unwrap()
                                .get(&device)
                                .is_some_and(|p| p.remote.is_some());
                        if !forwarded {
                            if let Some(ev) = InputEvent::from_midi(&device, &bytes) {
                                if e.input.by_hand(&ev) {
                                    e.somebody();
                                }
                                e.input_event(&ev);
                            }
                        }
                    }
                    // Not a sign of somebody at Pult: another console sends it.
                    Msg::Dmx(device, universe, data) => {
                        let evs = e.input.dmx(device, universe, &data);
                        for ev in evs {
                            e.input_event(&ev);
                        }
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let now = Instant::now();
        let feedback = if now >= next {
            next = now + TICK;
            let open: Vec<String> = outputs.lock().unwrap().keys().cloned().collect();
            engine
                .lock()
                .unwrap()
                .input_tick(TICK.as_secs_f32(), &|d| open.iter().any(|o| o == d))
        } else {
            vec![]
        };
        send_feedback(&outputs, feedback);
        let (screen, owner, keys) = {
            let mut e = crate::engine::lock(&engine);
            (
                std::mem::take(&mut e.screen_events),
                e.input_owner(),
                e.input_keys(),
            )
        };
        for ev in screen {
            let mut v = serde_json::to_value(&ev).unwrap_or_default();
            v["type"] = "input".into();
            // Only this screen acts on it (Engine::input_claims): encoders,
            // knob pushes and cue lists to the one that took the controller,
            // command keys to the one you type on (Engine::input_keys).
            v["to"] = if to_keys_screen(&ev) { keys } else { owner }.into();
            let _ = events.send(v.to_string());
        }
    }
}

/// Goes to the screen with the command line rather than the one with the
/// encoders: command keys (not a knob's push, Calc / Calc n, or the list
/// cursor's tap), executor keys completing a typed command, and Select.
fn to_keys_screen(ev: &pult_core::input::ScreenEvent) -> bool {
    use pult_core::input::ScreenEvent as E;
    match ev {
        E::Key { key, .. } => !(key == "Calc" || key.starts_with("Calc ") || key == "Cursor tap"),
        E::Object { .. } | E::Select { .. } => true,
        E::Encoder { .. } | E::CueList { .. } => false,
    }
}

fn send_feedback(outputs: &Outputs, fb: Vec<Feedback>) {
    if fb.is_empty() {
        return;
    }
    let mut outs = outputs.lock().unwrap();
    // HID devices on screens whose LEDs changed: one report each.
    let mut lit: Vec<String> = Vec::new();
    for f in fb {
        let Some(port) = outs.get_mut(&f.device) else {
            continue;
        };
        if let Some(r) = &mut port.remote {
            match &mut r.bridge {
                Some(b) => {
                    if b.feedback(&f.midi) && !lit.contains(&f.device) {
                        lit.push(f.device.clone());
                    }
                }
                None => {
                    let _ = r.send.send(serde_json::json!({
                        "type": "midi_out", "device": f.device, "data": f.midi,
                    }));
                }
            }
            continue;
        }
        match &mut port.local {
            Some(Out::Midi(c)) => {
                if let Err(e) = c.send(&f.midi) {
                    tracing::debug!("MIDI out {}: {e}", f.device);
                }
            }
            Some(Out::Hid(c)) => {
                let _ = c.send(f.midi);
            }
            None => {}
        }
    }
    for d in lit {
        if let Some(RemoteOut {
            send,
            bridge: Some(b),
            ..
        }) = outs.get(&d).and_then(|p| p.remote.as_ref())
        {
            let _ = send.send(hid_out(&d, b.as_ref()));
        }
    }
}

fn hid_out(device: &str, b: &dyn crate::hid::Bridge) -> serde_json::Value {
    serde_json::json!({ "type": "hid_out", "device": device, "report": b.lights() })
}

/// Finds MIDI ports every two seconds; connects new ones, drops gone ones.
fn midi_scanner(engine: Shared, tx: Sender<Msg>, outputs: Outputs) {
    let mut inputs: HashMap<String, midir::MidiInputConnection<()>> = HashMap::new();
    let mut warned = false;
    loop {
        // No MIDI system (a Linux box without ALSA sequencer): try again
        // now and then, not every two seconds.
        let wait = match scan(&tx, &mut inputs, &outputs, &engine) {
            Ok(()) => {
                warned = false;
                2
            }
            Err(e) => {
                if !warned {
                    tracing::warn!("MIDI unavailable: {e}");
                    warned = true;
                }
                60
            }
        };
        std::thread::sleep(Duration::from_secs(wait));
    }
}

fn scan(
    tx: &Sender<Msg>,
    inputs: &mut HashMap<String, midir::MidiInputConnection<()>>,
    outputs: &Outputs,
    engine: &Shared,
) -> Result<(), String> {
    let mi = midir::MidiInput::new(CLIENT).map_err(|e| e.to_string())?;
    let in_ports: Vec<(String, midir::MidiInputPort)> = mi
        .ports()
        .into_iter()
        .filter_map(|p| Some((mi.port_name(&p).ok()?, p)))
        .filter(|(n, _)| !is_own(n))
        .collect();
    let mo = midir::MidiOutput::new(CLIENT).map_err(|e| e.to_string())?;
    let out_ports: Vec<(String, midir::MidiOutputPort)> = mo
        .ports()
        .into_iter()
        .filter_map(|p| Some((mo.port_name(&p).ok()?, p)))
        .filter(|(n, _)| !is_own(n))
        .collect();

    inputs.retain(|n, _| in_ports.iter().any(|(m, _)| m == n));
    let mut new_inputs = Vec::new();
    for (name, port) in &in_ports {
        if inputs.contains_key(name) {
            continue;
        }
        let mi = midir::MidiInput::new(CLIENT).map_err(|e| e.to_string())?;
        let (tx, device) = (tx.clone(), name.clone());
        match mi.connect(
            port,
            "pult-in",
            move |_, msg, _| {
                let _ = tx.send(Msg::Midi(device.clone(), msg.to_vec(), false));
            },
            (),
        ) {
            Ok(c) => {
                tracing::info!("MIDI in: {name}");
                inputs.insert(name.clone(), c);
                new_inputs.push(name.clone());
            }
            Err(e) => tracing::warn!("MIDI in {name}: {e}"),
        }
    }

    let mut new_outputs = Vec::new();
    {
        let mut outs = outputs.lock().unwrap();
        for (n, p) in outs.iter_mut() {
            if matches!(p.local, Some(Out::Midi(_))) && !out_ports.iter().any(|(m, _)| m == n) {
                p.local = None;
            }
        }
        outs.retain(|_, p| p.local.is_some() || p.remote.is_some());
        for (name, port) in &out_ports {
            if outs.get(name).is_some_and(|p| p.local.is_some()) {
                continue;
            }
            let mo = midir::MidiOutput::new(CLIENT).map_err(|e| e.to_string())?;
            match mo.connect(port, "pult-out") {
                Ok(c) => {
                    tracing::info!("MIDI out: {name}");
                    outs.entry(name.clone()).or_default().local = Some(Out::Midi(c));
                    new_outputs.push(name.clone());
                }
                Err(e) => tracing::warn!("MIDI out {name}: {e}"),
            }
        }
    }

    let mut ports: Vec<MidiPort> = Vec::new();
    for (n, _) in &in_ports {
        ports.push(MidiPort {
            name: n.clone(),
            input: true,
            output: out_ports.iter().any(|(m, _)| m == n),
            kind: "midi",
            remote: false,
        });
    }
    for (n, _) in &out_ports {
        if !ports.iter().any(|p| &p.name == n) {
            ports.push(MidiPort {
                name: n.clone(),
                input: false,
                output: true,
                kind: "midi",
                remote: false,
            });
        }
    }
    let mut e = crate::engine::lock(engine);
    for n in &new_outputs {
        e.input.resend(n);
    }
    for n in &new_inputs {
        e.device_connected(n);
    }
    e.midi_ports = ports;
    Ok(())
}

/// Runs the HID scanner: bridged devices send their MIDI into the worker
/// and take feedback like a MIDI output.
fn hid_scanner(engine: Shared, tx: Sender<Msg>, outputs: Outputs) {
    let (e1, e2, o2) = (engine.clone(), engine, outputs.clone());
    crate::hid::scanner(
        move |device, midi| {
            let _ = tx.send(Msg::Midi(device.to_string(), midi, false));
        },
        move |opened| {
            outputs
                .lock()
                .unwrap()
                .entry(opened.name.clone())
                .or_default()
                .local = Some(Out::Hid(opened.send));
            let mut e = crate::engine::lock(&e1);
            e.input.resend(&opened.name);
            e.device_connected(&opened.name);
            e.hid_ports.push(MidiPort {
                name: opened.name,
                input: true,
                output: true,
                kind: "hid",
                remote: false,
            });
        },
        move |name| {
            let mut outs = o2.lock().unwrap();
            if let Some(p) = outs.get_mut(name) {
                p.local = None;
                if p.remote.is_none() {
                    outs.remove(name);
                }
            }
            drop(outs);
            crate::engine::lock(&e2)
                .hid_ports
                .retain(|p| p.name != name);
        },
    );
}

// ---- Controllers read by a screen's browser ------------------------------

type ToScreen = tokio::sync::mpsc::UnboundedSender<serde_json::Value>;

/// Screens that offer devices to read now. Only one reads each device; when
/// it lets one go (turned off, closed, reloaded) the others are asked to
/// offer theirs again (`{type: "devices_again"}`), so the next one takes it
/// over instead of nobody reading it until a screen reconnects.
static OFFERS: OnceLock<Mutex<HashMap<u64, ToScreen>>> = OnceLock::new();

/// The devices screen `client` reads in its browser (Web MIDI port names,
/// WebHID devices as vendor and product ids) from now on; none when it
/// goes. Returns the name each HID device gets (None: not a known device,
/// or another screen forwards it already). A device another screen already
/// forwards stays with that screen.
pub fn set_remote(
    client: u64,
    midi: &[String],
    hid: &[(u16, u16)],
    send: Option<&ToScreen>,
) -> Vec<Option<String>> {
    let Some((engine, _, outputs)) = INPUT.get() else {
        return vec![None; hid.len()];
    };
    let offers = OFFERS.get_or_init(Default::default);
    match send {
        Some(s) if !midi.is_empty() || !hid.is_empty() => {
            offers.lock().unwrap().insert(client, s.clone());
        }
        _ => {
            offers.lock().unwrap().remove(&client);
        }
    }
    let mut wanted: Vec<(String, Option<&crate::hid::Known>)> = Vec::new();
    for m in midi {
        if !is_own(m) && !wanted.iter().any(|(w, _)| w == m) {
            wanted.push((m.clone(), None));
        }
    }
    let mut hid_names = Vec::new();
    for &(vendor, product) in hid {
        let Some(k) = crate::hid::KNOWN
            .iter()
            .find(|k| k.vendor == vendor && k.product == product)
        else {
            hid_names.push(None);
            continue;
        };
        // A second one of the same model gets a number, as on this machine.
        let mut name = k.name.to_string();
        let mut n = 2;
        while wanted.iter().any(|(w, _)| w == &name) {
            name = format!("{} {n}", k.name);
            n += 1;
        }
        wanted.push((name.clone(), Some(k)));
        hid_names.push(Some(name));
    }
    let send = match send {
        Some(s) => s,
        None => {
            wanted.clear();
            hid_names.iter_mut().for_each(|n| *n = None);
            // Never used: nothing is added without a screen to send to.
            &tokio::sync::mpsc::unbounded_channel().0
        }
    };

    let (mut added, mut removed, mut lights) = (Vec::new(), Vec::new(), Vec::new());
    // Devices this screen forwards now, with their kind.
    let mut mine: Vec<(String, &'static str)> = Vec::new();
    {
        let mut outs = outputs.lock().unwrap();
        for (name, port) in outs.iter_mut() {
            if port.remote.as_ref().is_some_and(|r| r.client == client)
                && !wanted.iter().any(|(w, _)| w == name)
            {
                port.remote = None;
                removed.push(name.clone());
            }
        }
        outs.retain(|_, p| p.local.is_some() || p.remote.is_some());
        for (name, known) in &wanted {
            let port = outs.entry(name.clone()).or_default();
            let kind = if known.is_some() { "hid" } else { "midi" };
            match &port.remote {
                Some(r) if r.client == client => mine.push((name.clone(), kind)),
                Some(_) => {
                    if let Some(h) = hid_names.iter_mut().find(|h| h.as_ref() == Some(name)) {
                        *h = None;
                    }
                }
                None => {
                    let bridge = known.map(|k| (k.make)());
                    if let Some(b) = &bridge {
                        // Light up once so the device shows it is connected.
                        lights.push(hid_out(name, b.as_ref()));
                    }
                    port.remote = Some(RemoteOut {
                        client,
                        send: send.clone(),
                        bridge,
                    });
                    added.push(name.clone());
                    mine.push((name.clone(), kind));
                }
            }
        }
    }
    for l in lights {
        let _ = send.send(l);
    }
    let mut e = crate::engine::lock(engine);
    e.remote_ports.retain(|(c, _)| *c != client);
    for (name, kind) in mine {
        e.remote_ports.push((
            client,
            MidiPort {
                name,
                input: true,
                output: true,
                kind,
                remote: true,
            },
        ));
    }
    for n in &added {
        tracing::info!("{n}: read by screen {client}");
        e.input.resend(n);
        e.device_connected(n);
    }
    for n in &removed {
        tracing::info!("{n}: no longer read by screen {client}");
        // This machine's own port, if there is one, takes over.
        e.input.resend(n);
    }
    drop(e);
    if !removed.is_empty() {
        // Another screen offering it was turned down while this one read
        // it: every other screen offers again, the first answer takes it.
        for (c, s) in offers.lock().unwrap().iter() {
            if *c != client {
                let _ = s.send(serde_json::json!({ "type": "devices_again" }));
            }
        }
    }
    hid_names
}

/// MIDI bytes from a device screen `client` forwards.
pub fn remote_midi(client: u64, device: &str, data: Vec<u8>) {
    let Some((_, tx, outputs)) = INPUT.get() else {
        return;
    };
    let theirs = outputs
        .lock()
        .unwrap()
        .get(device)
        .and_then(|p| p.remote.as_ref())
        .is_some_and(|r| r.client == client);
    if theirs {
        let _ = tx.send(Msg::Midi(device.to_string(), data, true));
    }
}

/// A HID input report (report id first) from a device screen `client`
/// forwards: through the device's bridge to MIDI.
pub fn remote_hid(client: u64, device: &str, report: &[u8]) {
    let Some((_, tx, outputs)) = INPUT.get() else {
        return;
    };
    let msgs = match outputs
        .lock()
        .unwrap()
        .get_mut(device)
        .and_then(|p| p.remote.as_mut())
    {
        Some(RemoteOut {
            client: c,
            bridge: Some(b),
            ..
        }) if *c == client => b.input(report),
        _ => return,
    };
    for m in msgs {
        let _ = tx.send(Msg::Midi(device.to_string(), m, true));
    }
}

/// Ports Pult itself or the system make that are not controllers.
fn is_own(name: &str) -> bool {
    name.starts_with(CLIENT) || name.contains("Midi Through")
}

// ---- DMX input --------------------------------------------------------

/// Listens for Art-Net and sACN while the show asks for it.
fn dmx_input(engine: Shared, tx: Sender<Msg>) {
    let mut artnet: Option<UdpSocket> = None;
    let mut sacn: Option<(UdpSocket, Vec<u16>)> = None;
    let mut check = Instant::now();
    let mut buf = [0u8; 1024];
    // Art-Net universes Pult sends: its own broadcast comes back and is not input.
    let mut own: Vec<u16> = Vec::new();
    loop {
        if check <= Instant::now() {
            check = Instant::now() + Duration::from_secs(1);
            let (want_art, want_sacn, universes) = {
                let e = crate::engine::lock(&engine);
                let (i, o) = (&e.show.input, &e.show.output);
                own = o
                    .artnet
                    .iter()
                    .filter(|r| o.artnet_enabled && r.enabled)
                    .map(|r| r.port_address)
                    .collect();
                (i.artnet_in, i.sacn_in, i.sacn_in_universes.clone())
            };
            match (want_art, artnet.is_some()) {
                (true, false) => {
                    match crate::output::bind_shared(Ipv4Addr::UNSPECIFIED, pult_artnet::PORT) {
                        Ok(s) => {
                            tracing::info!("Art-Net input on UDP {}", pult_artnet::PORT);
                            artnet = Some(s)
                        }
                        Err(e) => {
                            tracing::warn!("Art-Net input: {e}");
                            crate::engine::lock(&engine).input_error =
                                Some(format!("Art-Net input: {e}"));
                        }
                    }
                }
                (false, true) => artnet = None,
                _ => {}
            }
            let rejoin = match &sacn {
                Some((_, u)) => !want_sacn || *u != universes,
                None => want_sacn,
            };
            if rejoin {
                sacn = None;
                if want_sacn {
                    match sacn_listener(&universes) {
                        Ok(s) => sacn = Some((s, universes)),
                        Err(e) => {
                            tracing::warn!("sACN input: {e}");
                            crate::engine::lock(&engine).input_error =
                                Some(format!("sACN input: {e}"));
                        }
                    }
                }
            }
        }
        if artnet.is_none() && sacn.is_none() {
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        let mut got = false;
        if let Some(s) = &artnet {
            while let Ok(n) = s.recv(&mut buf) {
                got = true;
                if let Some(p) = pult_artnet::parse_art_dmx(&buf[..n]) {
                    if !own.contains(&p.port_address) {
                        let _ = tx.send(Msg::Dmx("Art-Net", p.port_address, p.data.to_vec()));
                    }
                }
            }
        }
        if let Some((s, _)) = &sacn {
            while let Ok(n) = s.recv(&mut buf) {
                got = true;
                if let Some((universe, _, data)) = pult_sacn::parse_data_packet(&buf[..n]) {
                    let _ = tx.send(Msg::Dmx("sACN", universe, data.to_vec()));
                }
            }
        }
        if !got {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn sacn_listener(universes: &[u16]) -> std::io::Result<UdpSocket> {
    let s = crate::output::bind_shared(Ipv4Addr::UNSPECIFIED, 5568)?;
    for &u in universes {
        s.join_multicast_v4(&pult_sacn::multicast_addr(u), &Ipv4Addr::UNSPECIFIED)?;
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The screen that reads `device` now, if any.
    fn reader(device: &str) -> Option<u64> {
        let outputs = &INPUT.get().unwrap().2;
        let o = outputs.lock().unwrap();
        o.get(device)
            .and_then(|p| p.remote.as_ref())
            .map(|r| r.client)
    }

    fn asked_again(rx: &mut tokio::sync::mpsc::UnboundedReceiver<serde_json::Value>) -> bool {
        let mut asked = false;
        while let Ok(m) = rx.try_recv() {
            asked |= m["type"] == "devices_again";
        }
        asked
    }

    #[test]
    fn a_controller_one_screen_lets_go_goes_to_the_next_screen() {
        // No MIDI threads: only what screens forward.
        let dir = std::env::temp_dir().join(format!("pultd-input-{}", std::process::id()));
        let engine: Shared = Arc::new(Mutex::new(crate::engine::Engine::new(
            pult_core::sample::sample_show(),
            pult_core::showfile::ShowStore::new(dir),
            None,
        )));
        let _ = INPUT.set((engine, mpsc::channel().0, Arc::default()));
        let (a, mut ra) = tokio::sync::mpsc::unbounded_channel();
        let (b, mut rb) = tokio::sync::mpsc::unbounded_channel();
        let dev = vec!["X-TOUCH TEST".to_string()];

        // Both screens offer it: the first one reads it.
        set_remote(101, &dev, &[], Some(&a));
        set_remote(102, &dev, &[], Some(&b));
        assert_eq!(reader("X-TOUCH TEST"), Some(101));
        assert!(!asked_again(&mut rb));

        // The first lets go (controller input off): the second is asked to
        // offer again and then reads it.
        set_remote(101, &[], &[], Some(&a));
        assert_eq!(reader("X-TOUCH TEST"), None);
        assert!(asked_again(&mut rb));
        assert!(!asked_again(&mut ra));
        set_remote(102, &dev, &[], Some(&b));
        assert_eq!(reader("X-TOUCH TEST"), Some(102));

        // The first offers again: it waits, the second keeps reading.
        set_remote(101, &dev, &[], Some(&a));
        assert_eq!(reader("X-TOUCH TEST"), Some(102));

        // The second disconnects: the first is asked and takes over.
        set_remote(102, &[], &[], None);
        assert!(asked_again(&mut ra));
        set_remote(101, &dev, &[], Some(&a));
        assert_eq!(reader("X-TOUCH TEST"), Some(101));
    }
}
