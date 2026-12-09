//! Controller input I/O: MIDI in and out (midir; ports are found and
//! reconnected every two seconds, so controllers can be plugged in while
//! Pult runs), USB HID controllers bridged to MIDI (see [`crate::hid`]),
//! Art-Net and sACN as DMX input, and the worker that feeds
//! it all into the engine. What a control does lives in
//! [`pult_core::input`].

use crate::engine::Shared;
use pult_core::input::{Feedback, InputEvent};
use serde::Serialize;
use std::collections::HashMap;
use std::net::{Ipv4Addr, UdpSocket};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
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
}

/// Where feedback for a device goes.
enum Out {
    Midi(midir::MidiOutputConnection),
    /// MIDI feedback for a bridged HID device's thread.
    Hid(Sender<Vec<u8>>),
}

enum Msg {
    Midi(String, Vec<u8>),
    Dmx(&'static str, u16, Vec<u8>),
}

type Outputs = Arc<Mutex<HashMap<String, Out>>>;

const TICK: Duration = Duration::from_millis(20);
const CLIENT: &str = "Pult";

pub fn spawn(engine: Shared, events: broadcast::Sender<String>) {
    let (tx, rx) = mpsc::channel::<Msg>();
    let outputs: Outputs = Arc::default();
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
                    Msg::Midi(device, bytes) => {
                        if let Some(ev) = InputEvent::from_midi(&device, &bytes) {
                            e.input_event(&ev);
                        }
                    }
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
        let screen = std::mem::take(&mut crate::engine::lock(&engine).screen_events);
        for ev in screen {
            let mut v = serde_json::to_value(&ev).unwrap_or_default();
            v["type"] = "input".into();
            let _ = events.send(v.to_string());
        }
    }
}

fn send_feedback(outputs: &Outputs, fb: Vec<Feedback>) {
    if fb.is_empty() {
        return;
    }
    let mut outs = outputs.lock().unwrap();
    for f in fb {
        match outs.get_mut(&f.device) {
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
                let _ = tx.send(Msg::Midi(device.clone(), msg.to_vec()));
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
        outs.retain(|n, o| matches!(o, Out::Hid(_)) || out_ports.iter().any(|(m, _)| m == n));
        for (name, port) in &out_ports {
            if outs.contains_key(name) {
                continue;
            }
            let mo = midir::MidiOutput::new(CLIENT).map_err(|e| e.to_string())?;
            match mo.connect(port, "pult-out") {
                Ok(c) => {
                    tracing::info!("MIDI out: {name}");
                    outs.insert(name.clone(), Out::Midi(c));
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
        });
    }
    for (n, _) in &out_ports {
        if !ports.iter().any(|p| &p.name == n) {
            ports.push(MidiPort {
                name: n.clone(),
                input: false,
                output: true,
                kind: "midi",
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
            let _ = tx.send(Msg::Midi(device.to_string(), midi));
        },
        move |opened| {
            outputs
                .lock()
                .unwrap()
                .insert(opened.name.clone(), Out::Hid(opened.send));
            let mut e = crate::engine::lock(&e1);
            e.input.resend(&opened.name);
            e.device_connected(&opened.name);
            e.hid_ports.push(MidiPort {
                name: opened.name,
                input: true,
                output: true,
                kind: "hid",
            });
        },
        move |name| {
            o2.lock().unwrap().remove(name);
            crate::engine::lock(&e2)
                .hid_ports
                .retain(|p| p.name != name);
        },
    );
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
