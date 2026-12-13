//! USB HID controllers that have no MIDI of their own (Native Instruments
//! Traktor Kontrol F1). Each is bridged to MIDI: its reports become MIDI
//! messages from a device named like a MIDI port, and MIDI feedback sent
//! to that name lights its LEDs. Everything after the bridge (bindings,
//! learn, pickup, feedback) is the plain MIDI path, so a bridged device is
//! mapped like any other controller. Control names and feedback styles live
//! in the device's profile in [`pult_core::input`].

use pult_core::input::{BRIDGE_COLOR, BRIDGE_DISPLAY};
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

/// Translates one device's reports to MIDI and MIDI feedback to its LEDs.
pub trait Bridge: Send {
    /// MIDI messages for an input report (report id first).
    fn input(&mut self, report: &[u8]) -> Vec<Vec<u8>>;
    /// Applies a MIDI feedback message; true if the LEDs changed.
    fn feedback(&mut self, midi: &[u8]) -> bool;
    /// The output report holding every LED (report id first).
    fn lights(&self) -> &[u8];
}

pub struct Known {
    pub name: &'static str,
    pub vendor: u16,
    pub product: u16,
    pub make: fn() -> Box<dyn Bridge>,
}

pub const KNOWN: &[Known] = &[Known {
    name: "Traktor Kontrol F1",
    vendor: 0x17cc,
    product: 0x1120,
    make: || Box::new(KontrolF1::default()),
}];

/// A bridged device is open: `send` takes MIDI feedback for it.
pub struct Opened {
    pub name: String,
    pub send: Sender<Vec<u8>>,
}

/// Finds known HID devices every two seconds and runs a thread per open
/// device. `opened` is told about each new device, `closed` when it goes.
pub fn scanner(
    midi_in: impl Fn(&str, Vec<u8>) + Send + Clone + 'static,
    opened: impl Fn(Opened) + Send + 'static,
    closed: impl Fn(&str) + Send + Clone + 'static,
) {
    let mut api = match hidapi::HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            tracing::warn!("HID unavailable: {e}");
            return;
        }
    };
    let (gone_tx, gone_rx) = mpsc::channel::<String>();
    // Device key (vendor:product:serial) -> name, for devices with a running thread (or that
    // failed to open: those are not retried until unplugged).
    let mut running: HashMap<String, String> = HashMap::new();
    loop {
        while let Ok(p) = gone_rx.try_recv() {
            running.remove(&p);
        }
        if let Err(e) = api.refresh_devices() {
            tracing::debug!("HID scan: {e}");
        }
        // Devices that failed to open are tried again once replugged.
        let present: Vec<String> = api
            .device_list()
            .map(|i| {
                format!(
                    "{:04x}:{:04x}:{}",
                    i.vendor_id(),
                    i.product_id(),
                    i.serial_number().unwrap_or_default()
                )
            })
            .collect();
        running.retain(|p, n| !n.is_empty() || present.contains(p));
        for info in api.device_list() {
            let Some(k) = KNOWN
                .iter()
                .find(|k| k.vendor == info.vendor_id() && k.product == info.product_id())
            else {
                continue;
            };
            // One thread per device, even if it lists several interfaces.
            let path = format!(
                "{:04x}:{:04x}:{}",
                k.vendor,
                k.product,
                info.serial_number().unwrap_or_default()
            );
            if running.contains_key(&path) {
                continue;
            }
            let dev = match info.open_device(&api) {
                Ok(d) => d,
                Err(e) => {
                    tracing::warn!("HID {}: {e}", k.name);
                    // Do not retry (and warn) every two seconds.
                    running.insert(path, String::new());
                    continue;
                }
            };
            // A second one of the same model gets a number.
            let mut name = k.name.to_string();
            let mut n = 2;
            while running.values().any(|n| n == &name) {
                name = format!("{} {n}", k.name);
                n += 1;
            }
            tracing::info!("HID: {name}");
            running.insert(path.clone(), name.clone());
            let (tx, rx) = mpsc::channel();
            opened(Opened {
                name: name.clone(),
                send: tx,
            });
            let (midi_in, closed, gone_tx, bridge) =
                (midi_in.clone(), closed.clone(), gone_tx.clone(), (k.make)());
            std::thread::Builder::new()
                .name(format!("hid {name}"))
                .spawn(move || {
                    run(dev, bridge, &name, rx, &midi_in);
                    tracing::info!("HID gone: {name}");
                    closed(&name);
                    let _ = gone_tx.send(path);
                })
                .expect("spawn hid thread");
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// Reads reports and writes LED changes until the device goes away.
fn run(
    dev: hidapi::HidDevice,
    mut bridge: Box<dyn Bridge>,
    name: &str,
    feedback: Receiver<Vec<u8>>,
    midi_in: &impl Fn(&str, Vec<u8>),
) {
    let mut buf = [0u8; 64];
    // Light up once so the device shows it is connected.
    let _ = dev.write(bridge.lights());
    loop {
        match dev.read_timeout(&mut buf, 5) {
            Ok(0) => {}
            Ok(n) => {
                tracing::trace!("HID {name}: {:02x?}", &buf[..n]);
                for m in bridge.input(&buf[..n]) {
                    midi_in(name, m);
                }
            }
            Err(e) => {
                tracing::debug!("HID read {name}: {e}");
                return;
            }
        }
        let mut changed = false;
        loop {
            match feedback.try_recv() {
                Ok(m) => changed |= bridge.feedback(&m),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        if changed {
            if let Err(e) = dev.write(bridge.lights()) {
                tracing::debug!("HID write {name}: {e}");
                return;
            }
        }
    }
}

// ---- Traktor Kontrol F1 -------------------------------------------------

/// Kontrol F1 as MIDI, all on channel 1 (names in the core profile):
/// pads notes 0-15 (top left first, row by row), buttons notes 16-28,
/// Stop 1-4 notes 29-32, Browse encoder CC 1 relative (1 = +1, 127 = -1),
/// knobs pitch bend ch 1-4 and faders pitch bend ch 5-8 (12-bit hardware,
/// so pitch bend for full resolution).
///
/// Report layout from the Mixxx F1 HID mapping: input report 0x01 with
/// buttons as a 32-bit little-endian mask at byte 1, the encoder at byte 5
/// and knobs then faders as 16-bit values from byte 6; output report 0x80
/// with 7-segment display (1-16), button LEDs (17-24), pads as blue, red,
/// green (25-72) and the Stop LEDs (73-80), each 0-127.
pub struct KontrolF1 {
    buttons: u32,
    encoder: Option<u8>,
    analog: [Option<u16>; 8],
    lights: [u8; 81],
}

impl Default for KontrolF1 {
    fn default() -> Self {
        let mut lights = [0u8; 81];
        lights[0] = 0x80;
        // All dark until Pult's feedback says what to show.
        KontrolF1 {
            buttons: 0,
            encoder: None,
            analog: [None; 8],
            lights,
        }
    }
}

/// Knobs and faders top out a little under 4095 (4088 seen at full).
const F1_MAX: u16 = 4088;

/// Button bits in input order: (mask, note).
const F1_BUTTONS: [(u32, u8); 29] = [
    (0x80, 0),
    (0x40, 1),
    (0x20, 2),
    (0x10, 3),
    (0x08, 4),
    (0x04, 5),
    (0x02, 6),
    (0x01, 7),
    (0x8000, 8),
    (0x4000, 9),
    (0x2000, 10),
    (0x1000, 11),
    (0x0800, 12),
    (0x0400, 13),
    (0x0200, 14),
    (0x0100, 15),
    (0x0800_0000, 16), // Sync
    (0x0400_0000, 17), // Quant
    (0x0200_0000, 18), // Capture
    (0x0080_0000, 19), // Shift
    (0x0040_0000, 20), // Reverse
    (0x0020_0000, 21), // Type
    (0x0010_0000, 22), // Size
    (0x0008_0000, 23), // Browse
    (0x0004_0000, 24), // Browse encoder push
    (0x8000_0000, 29), // Stop 1
    (0x4000_0000, 30), // Stop 2
    (0x2000_0000, 31), // Stop 3
    (0x1000_0000, 32), // Stop 4
];

/// Single-colour button LED byte per note 16-24 (encoder push has none).
fn f1_button_led(note: u8) -> Option<usize> {
    Some(match note {
        16 => 24, // Sync
        17 => 23, // Quant
        18 => 22, // Capture
        19 => 21, // Shift
        20 => 20, // Reverse
        21 => 19, // Type
        22 => 18, // Size
        23 => 17, // Browse
        _ => return None,
    })
}

impl KontrolF1 {
    fn set_pad(&mut self, pad: usize, vel: u8) {
        // On: Pult amber. Dim: white, scaled by velocity. 0: dark.
        let (r, g, b) = if vel >= 64 {
            (127, 48, 0)
        } else {
            // Red is the weak LED: equal values look light blue, this mix
            // looks white (checked on an F1).
            (vel, vel / 2, vel * 2 / 5)
        };
        let i = 25 + pad * 3;
        self.lights[i] = b;
        self.lights[i + 1] = r;
        self.lights[i + 2] = g;
    }
}

impl Bridge for KontrolF1 {
    fn input(&mut self, r: &[u8]) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        if r.len() < 22 || r[0] != 0x01 {
            return out;
        }
        let buttons = u32::from_le_bytes([r[1], r[2], r[3], r[4]]);
        let changed = buttons ^ self.buttons;
        for (mask, note) in F1_BUTTONS {
            if changed & mask != 0 {
                let vel = if buttons & mask != 0 { 127 } else { 0 };
                out.push(vec![0x90, note, vel]);
            }
        }
        self.buttons = buttons;

        let enc = r[5];
        if let Some(old) = self.encoder {
            let d = encoder_delta(old, enc);
            if d != 0 {
                out.push(vec![0xb0, 1, (d.clamp(-63, 63) as i8) as u8 & 0x7f]);
            }
        }
        self.encoder = Some(enc);

        for i in 0..8 {
            let v = u16::from_le_bytes([r[6 + i * 2], r[7 + i * 2]]).min(F1_MAX);
            // Ignore one-step jitter of the 12-bit pots.
            if self.analog[i].is_some_and(|o| o.abs_diff(v) < 2 && v != 0 && v != F1_MAX) {
                continue;
            }
            if self.analog[i] == Some(v) {
                continue;
            }
            self.analog[i] = Some(v);
            let v14 = (v as u32 * 16383 / F1_MAX as u32) as u16;
            out.push(vec![0xe0 | i as u8, (v14 & 0x7f) as u8, (v14 >> 7) as u8]);
        }
        out
    }

    fn feedback(&mut self, m: &[u8]) -> bool {
        let before = self.lights;
        if let Some(&[pad, r, g, b, ..]) = m.strip_prefix(&BRIDGE_COLOR[..]) {
            if pad < 16 {
                let i = 25 + pad as usize * 3;
                // Red is the weak LED: give it a little more (see set_pad).
                self.lights[i] = b.min(127);
                self.lights[i + 1] = r.min(127);
                self.lights[i + 2] = (g as u16 * 3 / 4) as u8;
            }
            return self.lights != before;
        }
        if let Some(text) = m.strip_prefix(&BRIDGE_DISPLAY[..]) {
            let text = text.strip_suffix(&[0xf7]).unwrap_or(text);
            let mut chars = [b' '; 2];
            for (c, b) in chars.iter_mut().zip(text) {
                *c = *b;
            }
            // Left digit bytes 10-16, right 2-8 (dots at 9 and 1 stay off).
            for (start, c) in [(10, chars[0]), (2, chars[1])] {
                let segs = seven_segment(c);
                for (k, on) in segs.iter().enumerate() {
                    self.lights[start + k] = if *on { 127 } else { 0 };
                }
            }
            return self.lights != before;
        }
        if m.len() < 3 || m[0] & 0xf0 != 0x90 {
            return false;
        }
        let (note, vel) = (m[1], m[2].min(127));
        match note {
            0..=15 => self.set_pad(note as usize, vel),
            29..=32 => {
                // Stop n has two LEDs; Stop 1 is the last pair.
                let i = 79 - (note as usize - 29) * 2;
                self.lights[i] = vel;
                self.lights[i + 1] = vel;
            }
            n => match f1_button_led(n) {
                Some(i) => self.lights[i] = vel,
                None => return false,
            },
        }
        self.lights != before
    }

    fn lights(&self) -> &[u8] {
        &self.lights
    }
}

/// Segments of one F1 display digit in report order: middle, bottom
/// right, top right, top, top left, bottom left, bottom (from Mixxx's
/// digit table). Unknown characters are blank.
fn seven_segment(c: u8) -> [bool; 7] {
    // Bits: a top, b top right, c bottom right, d bottom, e bottom left,
    // f top left, g middle.
    let bits: u8 = match c.to_ascii_uppercase() {
        b'0' | b'O' => 0b0111111,
        b'1' => 0b0000110,
        b'2' => 0b1011011,
        b'3' => 0b1001111,
        b'4' => 0b1100110,
        b'5' | b'S' => 0b1101101,
        b'6' => 0b1111101,
        b'7' => 0b0000111,
        b'8' => 0b1111111,
        b'9' => 0b1101111,
        b'A' => 0b1110111,
        b'B' => 0b1111100,
        b'C' => 0b0111001,
        b'D' => 0b1011110,
        b'E' => 0b1111001,
        b'F' => 0b1110001,
        b'H' => 0b1110110,
        b'I' => 0b0000100,
        b'L' => 0b0111000,
        b'P' => 0b1110011,
        b'U' => 0b0111110,
        b'-' => 0b1000000,
        _ => 0,
    };
    let on = |bit: u8| bits & (1 << bit) != 0;
    // a=0 b=1 c=2 d=3 e=4 f=5 g=6 -> report order g, c, b, a, f, e, d.
    [on(6), on(2), on(1), on(0), on(5), on(4), on(3)]
}

/// Steps between two encoder readings. The F1 browse encoder counts in
/// four bits (0-15); a full byte counter wraps the same way.
fn encoder_delta(old: u8, new: u8) -> i32 {
    if old < 16 && new < 16 {
        ((new as i32 - old as i32 + 8).rem_euclid(16)) - 8
    } else {
        (new.wrapping_sub(old) as i8) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pult_core::input::{Control, InputEvent};

    fn report(buttons: u32, enc: u8, analog: [u16; 8]) -> Vec<u8> {
        let mut r = vec![0x01];
        r.extend(buttons.to_le_bytes());
        r.push(enc);
        for a in analog {
            r.extend(a.to_le_bytes());
        }
        r
    }

    #[test]
    fn f1_pads_buttons_faders() {
        let mut f1 = KontrolF1::default();
        // First report: every analog control reports where it is.
        let first = f1.input(&report(0, 3, [0; 8]));
        assert_eq!(first.len(), 8);
        // Pad 1 (top left) pressed.
        let m = f1.input(&report(0x80, 3, [0; 8]));
        assert_eq!(m, vec![vec![0x90, 0, 127]]);
        let ev = InputEvent::from_midi("Traktor Kontrol F1", &m[0]).unwrap();
        assert_eq!(
            ev.control,
            Control::Note {
                channel: 1,
                number: 0
            }
        );
        // Released, Shift pressed.
        let m = f1.input(&report(0x0080_0000, 3, [0; 8]));
        assert_eq!(m, vec![vec![0x90, 0, 0], vec![0x90, 19, 127]]);
        // Fader 1 full up: pitch bend on channel 5.
        let mut a = [0u16; 8];
        a[4] = 4095;
        let m = f1.input(&report(0x0080_0000, 3, a));
        assert_eq!(m, vec![vec![0xe4, 0x7f, 0x7f]]);
        // Encoder one step down, across the wrap.
        let m = f1.input(&report(0x0080_0000, 3, a));
        assert!(m.is_empty());
        let mut f = KontrolF1::default();
        f.input(&report(0, 0, [0; 8]));
        let m = f.input(&report(0, 15, [0; 8]));
        assert_eq!(m, vec![vec![0xb0, 1, 127]]);
        let m = f.input(&report(0, 1, [0; 8]));
        assert_eq!(m, vec![vec![0xb0, 1, 2]]);
    }

    #[test]
    fn f1_feedback_lights() {
        let mut f1 = KontrolF1::default();
        assert_eq!(f1.lights()[0], 0x80);
        assert_eq!(f1.lights().len(), 81);
        // Pad 16 lit: amber (red byte full).
        assert!(f1.feedback(&[0x90, 15, 127]));
        assert_eq!(&f1.lights()[70..73], &[0, 127, 48]);
        assert!(!f1.feedback(&[0x90, 15, 127]));
        // Stop 1: last two bytes.
        assert!(f1.feedback(&[0x90, 29, 127]));
        assert_eq!(&f1.lights()[79..81], &[127, 127]);
        // Shift LED.
        assert!(f1.feedback(&[0x90, 19, 100]));
        assert_eq!(f1.lights()[21], 100);
        assert!(!f1.feedback(&[0xb0, 1, 1]));
    }

    #[test]
    fn f1_display() {
        let mut f1 = KontrolF1::default();
        let mut m = BRIDGE_DISPLAY.to_vec();
        m.extend(b" 7");
        m.push(0xf7);
        assert!(f1.feedback(&m));
        // Left blank, right "7" = top, top right, bottom right (Mixxx: [0,40,40,40,0,0,0]).
        assert_eq!(&f1.lights()[10..17], &[0; 7]);
        assert_eq!(&f1.lights()[2..9], &[0, 127, 127, 127, 0, 0, 0]);
        assert!(!f1.feedback(&m));
    }
}
