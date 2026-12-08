//! Controller input: hardware controls (MIDI, DMX in, gamepad) bound to
//! console controls. A binding names a control on a device and a console
//! target (an executor fader or key on the current page, an encoder, a
//! command key, a master), never a show object: what Executor 3 does stays
//! in the show, so a controller can be swapped and the show still works.
//!
//! Devices need no profile. A profile (see [`profile_for`]) only adds
//! control names and feedback (motor faders, LEDs). Faders without motors
//! pick up: they do nothing until the hardware passes the console level.
//!
//! Pure logic, no I/O: `pultd` reads the hardware, feeds [`InputEvent`]s to
//! [`InputRuntime::event`] and sends the [`Feedback`] that
//! [`InputRuntime::tick`] returns.

use crate::model::ExecutorId;
use crate::state::EngineState;
use crate::Show;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Controller setup saved with the show.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InputConfig {
    #[serde(default)]
    pub bindings: Vec<Binding>,
    /// Listen for Art-Net DMX (UDP 6454, shared) as an input source.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub artnet_in: bool,
    /// Listen for sACN (E1.31) as an input source, on `sacn_in_universes`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sacn_in: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sacn_in_universes: Vec<u16>,
}

impl InputConfig {
    pub fn is_empty(&self) -> bool {
        self == &InputConfig::default()
    }
}

/// One hardware control on one device.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Control {
    /// MIDI control change. Channel 1-16.
    Cc { channel: u8, number: u8 },
    /// MIDI note (velocity > 0 is a press).
    Note { channel: u8, number: u8 },
    /// MIDI pitch bend (14 bit), e.g. Mackie Control motor faders.
    PitchBend { channel: u8 },
    /// One DMX channel (1-512) of an input universe. Universe as on the
    /// wire: Art-Net port address (0 = 0:0:0) or sACN universe.
    Dmx { universe: u16, channel: u16 },
    /// Gamepad button (browser Gamepad API index).
    Button { index: u16 },
    /// Gamepad axis, -1..1.
    Axis { index: u16 },
}

impl Control {
    pub fn label(&self) -> String {
        match self {
            Control::Cc { channel, number } => format!("CC {number} · ch {channel}"),
            Control::Note { channel, number } => format!("Note {number} · ch {channel}"),
            Control::PitchBend { channel } => format!("Pitch bend · ch {channel}"),
            Control::Dmx { universe, channel } => format!("DMX {universe}.{channel}"),
            Control::Button { index } => format!("Button {index}"),
            Control::Axis { index } => format!("Axis {index}"),
        }
    }
}

/// Console controls a hardware control can drive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InputTarget {
    /// Executor fader at `slot`; `page: None` follows the current page.
    ExecutorFader {
        slot: u16,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<u16>,
    },
    /// Executor key `key` (0 = top) at `slot`.
    ExecutorKey {
        slot: u16,
        key: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<u16>,
    },
    /// Encoder `index` (1-6) of the encoder bar; the screen decides which
    /// attribute it is on.
    Encoder {
        index: u8,
    },
    /// A command key by its label ("Please", "Store", "Clear", "7" …); the
    /// screen with controller input on acts as if it was pressed.
    Key {
        key: String,
    },
    GrandMaster,
    PageNext,
    PagePrev,
    /// Goes to page `page`; its LED is lit while that page is current.
    Page {
        page: u16,
    },
    Blackout,
}

impl InputTarget {
    /// Targets the screen handles (command line, encoder bar).
    pub fn is_screen(&self) -> bool {
        matches!(self, InputTarget::Encoder { .. } | InputTarget::Key { .. })
    }
}

/// How a control's values are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputMode {
    /// From the target: faders absolute, keys press/release, encoders
    /// from an absolute knob (the change is the step).
    #[default]
    Auto,
    /// Endless encoder, two's complement: 1 = +1, 127 = -1.
    RelativeTwos,
    /// Endless encoder, sign bit (Mackie): 1 = +1, 65 = -1.
    RelativeSigned,
    /// Endless encoder, offset 64: 65 = +1, 63 = -1.
    RelativeOffset,
    /// Stick: the deflection sets a speed (gamepad).
    Rate,
    /// Key: each press toggles on/off (for blackout, flash …).
    Toggle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    /// Device name (MIDI port name, "Art-Net", "sACN", gamepad id).
    pub device: String,
    pub control: Control,
    pub target: InputTarget,
    #[serde(default, skip_serializing_if = "is_default")]
    pub mode: InputMode,
    /// Send the console state back (motor fader, LED). Default: if the
    /// device profile has feedback for this control.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feedback: Option<bool>,
    /// Hardware name of the control, e.g. "Fader 1" (from the profile or
    /// typed in).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    v == &T::default()
}

impl Binding {
    pub fn feedback_on(&self) -> bool {
        self.feedback.unwrap_or_else(|| {
            profile_for(&self.device).is_some_and(|p| p.feedback(&self.control).is_some())
        })
    }
    /// Faders without feedback (no motor) pick up.
    pub fn pickup(&self) -> bool {
        !self.feedback_on()
    }
}

/// A value from a hardware control.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputEvent {
    pub device: String,
    pub control: Control,
    /// Normalised: 0..1 (MIDI, DMX, buttons), -1..1 for axes.
    pub value: f32,
    /// As received (MIDI data byte, 14-bit pitch bend, DMX level), for
    /// relative encoders.
    #[serde(default)]
    pub raw: i32,
}

impl InputEvent {
    /// From MIDI bytes; `None` for messages Pult does not use.
    pub fn from_midi(device: &str, msg: &[u8]) -> Option<InputEvent> {
        let status = *msg.first()?;
        let channel = (status & 0x0f) + 1;
        let (control, raw, value) = match status & 0xf0 {
            0x90 | 0x80 => {
                let vel = if status & 0xf0 == 0x80 {
                    0
                } else {
                    *msg.get(2)?
                };
                let number = *msg.get(1)?;
                (
                    Control::Note { channel, number },
                    vel as i32,
                    vel as f32 / 127.0,
                )
            }
            0xb0 => {
                let (number, v) = (*msg.get(1)?, *msg.get(2)?);
                (Control::Cc { channel, number }, v as i32, v as f32 / 127.0)
            }
            0xe0 => {
                let v = (*msg.get(1)? as i32) | ((*msg.get(2)? as i32) << 7);
                (Control::PitchBend { channel }, v, v as f32 / 16383.0)
            }
            _ => return None,
        };
        Some(InputEvent {
            device: device.to_string(),
            control,
            value,
            raw,
        })
    }
}

/// Something the screen does: a command key or an encoder turn. Sent to
/// the UI, which acts on the screen that has controller input on.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "target", rename_all = "snake_case")]
pub enum ScreenEvent {
    Key {
        key: String,
        pressed: bool,
    },
    /// `delta` in attribute range units (1.0 = full range).
    Encoder {
        index: u8,
        delta: f32,
    },
}

/// A message to send back to a device.
#[derive(Debug, Clone, PartialEq)]
pub struct Feedback {
    pub device: String,
    pub midi: Vec<u8>,
}

/// What learn has seen so far: the control that moved and its range.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Learned {
    pub device: String,
    pub control: Control,
    pub label: String,
    /// Profile name of the control, if there is one.
    pub name: Option<String>,
    /// "button", "fader", "encoder" (relative) or "stick".
    pub detected: &'static str,
    pub mode: InputMode,
    pub min: i32,
    pub max: i32,
}

#[derive(Debug, Clone, Default)]
struct BindState {
    last_hw: Option<f32>,
    /// What this binding last set: target executor (None = grand master)
    /// and level. The fader is picked up while the console still shows it.
    sent: Option<(Option<ExecutorId>, f32)>,
    /// Feedback last sent, so only changes go out.
    fb: Option<Vec<u8>>,
    /// Rate encoders: current deflection.
    rate: f32,
    /// Toggle keys: current state.
    toggled: bool,
    /// Executor key held down: the executor it went to, so the release
    /// reaches the same executor after a page change (MA3 behaviour).
    held: Option<ExecutorId>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct DeviceSeen {
    pub kind: &'static str,
    /// Seconds (engine time) of the last message.
    pub last_seen: f64,
}

/// Runtime side of controller input: pickup, learn, feedback state.
#[derive(Debug, Default)]
pub struct InputRuntime {
    states: BTreeMap<(String, Control), BindState>,
    /// Learn is on: the next control that moves is reported in `learned`.
    pub learning: bool,
    pub learned: Option<Learned>,
    learn_values: Vec<i32>,
    /// Devices that sent something.
    pub seen: BTreeMap<String, DeviceSeen>,
    /// Last DMX seen per (device, universe), to only act on changes.
    dmx: BTreeMap<(String, u16), Vec<u8>>,
}

/// Encoder step per tick of a relative encoder (the same as a wheel notch).
pub const ENCODER_TICK: f32 = 0.01;
/// Full stick deflection turns an encoder by this much per second.
pub const RATE_PER_SECOND: f32 = 0.5;
/// Fader within this of the console level picks up.
const PICKUP: f32 = 0.02;

impl InputRuntime {
    pub fn learn(&mut self, on: bool) {
        self.learning = on;
        self.learned = None;
        self.learn_values.clear();
    }

    /// Forget feedback sent to `device` so everything is sent again (it
    /// was just plugged in).
    pub fn resend(&mut self, device: &str) {
        for ((d, _), s) in self.states.iter_mut() {
            if d == device {
                s.fb = None;
            }
        }
    }

    /// One DMX universe arrived from `device` ("Art-Net"/"sACN"). Only
    /// channels that changed since the last packet become events.
    pub fn dmx(&mut self, device: &str, universe: u16, data: &[u8]) -> Vec<InputEvent> {
        let key = (device.to_string(), universe);
        let prev = self.dmx.get(&key);
        let mut out = Vec::new();
        for (i, &v) in data.iter().enumerate() {
            let old = prev.and_then(|p| p.get(i).copied());
            let control = Control::Dmx {
                universe,
                channel: i as u16 + 1,
            };
            // First packet: nothing moved yet, but faders now know where
            // the hardware is (for pickup).
            if prev.is_none() {
                self.states
                    .entry((device.to_string(), control))
                    .or_default()
                    .last_hw = Some(v as f32 / 255.0);
                continue;
            }
            if old != Some(v) {
                out.push(InputEvent {
                    device: device.to_string(),
                    control,
                    value: v as f32 / 255.0,
                    raw: v as i32,
                });
            }
        }
        self.dmx.insert(key, data.to_vec());
        out
    }

    /// Handles one hardware value: learn, or drive the bound console
    /// control. Returns what the screen has to do.
    pub fn event(
        &mut self,
        show: &Show,
        bindings: &[Binding],
        st: &mut EngineState,
        ev: &InputEvent,
        now: f64,
    ) -> Vec<ScreenEvent> {
        let kind = match ev.control {
            Control::Dmx { .. } => "dmx",
            Control::Button { .. } | Control::Axis { .. } => "gamepad",
            _ => "midi",
        };
        let seen = self.seen.entry(ev.device.clone()).or_default();
        seen.kind = kind;
        seen.last_seen = now;
        if self.learning {
            self.learn_event(ev);
            return vec![];
        }
        let mut out = Vec::new();
        for b in bindings
            .iter()
            .filter(|b| b.device == ev.device && b.control == ev.control)
        {
            let s = self
                .states
                .entry((b.device.clone(), b.control.clone()))
                .or_default();
            if let Some(e) = drive(show, st, b, s, ev, now) {
                out.push(e);
            }
            s.last_hw = Some(ev.value);
        }
        out
    }

    fn learn_event(&mut self, ev: &InputEvent) {
        // Releases and centred sticks do not start learning a control.
        let at_rest = match ev.control {
            Control::Note { .. } | Control::Button { .. } => ev.value <= 0.0,
            Control::Axis { .. } => ev.value.abs() < 0.3,
            _ => false,
        };
        let same = self
            .learned
            .as_ref()
            .is_some_and(|l| l.device == ev.device && l.control == ev.control);
        if !same {
            if at_rest {
                return;
            }
            self.learn_values.clear();
        }
        self.learn_values.push(ev.raw);
        if self.learn_values.len() > 64 {
            self.learn_values.remove(0);
        }
        let (detected, mode) = detect(&ev.control, &self.learn_values);
        let (min, max) = self
            .learn_values
            .iter()
            .fold((i32::MAX, i32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        let (min, max) = match &self.learned {
            Some(l) if same => (l.min.min(min), l.max.max(max)),
            _ => (min, max),
        };
        self.learned = Some(Learned {
            device: ev.device.clone(),
            control: ev.control.clone(),
            label: ev.control.label(),
            name: profile_for(&ev.device).and_then(|p| p.name(&ev.control)),
            detected,
            mode,
            min,
            max,
        });
    }

    /// Runs rate encoders (sticks) for `dt` seconds and works out feedback
    /// for every binding with feedback on. Call ~50 times a second.
    pub fn tick(
        &mut self,
        show: &Show,
        bindings: &[Binding],
        st: &EngineState,
        dt: f32,
        outputs: &dyn Fn(&str) -> bool,
    ) -> (Vec<ScreenEvent>, Vec<Feedback>) {
        let mut screen = Vec::new();
        let mut fb = Vec::new();
        for b in bindings {
            let key = (b.device.clone(), b.control.clone());
            if b.mode == InputMode::Rate {
                if let (Some(s), InputTarget::Encoder { index }) =
                    (self.states.get(&key), &b.target)
                {
                    if s.rate != 0.0 {
                        screen.push(ScreenEvent::Encoder {
                            index: *index,
                            delta: s.rate * RATE_PER_SECOND * dt,
                        });
                    }
                }
            }
            if !b.feedback_on() || !outputs(&b.device) {
                continue;
            }
            let s = self.states.entry(key).or_default();
            let Some(level) = target_level(show, st, &b.target, s) else {
                continue;
            };
            let Some(msg) = feedback_message(b, level) else {
                continue;
            };
            if s.fb.as_ref() != Some(&msg) {
                s.fb = Some(msg.clone());
                fb.push(Feedback {
                    device: b.device.clone(),
                    midi: msg,
                });
            }
        }
        (screen, fb)
    }
}

/// Learn's guess at what kind of control this is.
fn detect(c: &Control, values: &[i32]) -> (&'static str, InputMode) {
    match c {
        Control::Note { .. } | Control::Button { .. } => ("button", InputMode::Auto),
        Control::PitchBend { .. } => ("fader", InputMode::Auto),
        Control::Axis { .. } => ("stick", InputMode::Rate),
        Control::Dmx { .. } => ("fader", InputMode::Auto),
        Control::Cc { .. } => {
            let all = |f: &dyn Fn(i32) -> bool| values.iter().all(|&v| f(v));
            // Endless encoders send small steps around a centre, over and
            // over; a fader moves through its range.
            if values.len() >= 3 {
                if all(&|v| (1..=8).contains(&v) || (120..=127).contains(&v)) {
                    return ("encoder", InputMode::RelativeTwos);
                }
                if all(&|v| (1..=8).contains(&v) || (65..=72).contains(&v)) {
                    return ("encoder", InputMode::RelativeSigned);
                }
                if all(&|v| (56..=72).contains(&v) && v != 64) {
                    return ("encoder", InputMode::RelativeOffset);
                }
            }
            if all(&|v| v == 0 || v == 127) {
                ("button", InputMode::Auto)
            } else {
                ("fader", InputMode::Auto)
            }
        }
    }
}

fn exec_for(show: &Show, st: &EngineState, slot: u16, page: Option<u16>) -> Option<ExecutorId> {
    st.executor_at(show, page, slot).ok()
}

/// What the console shows for an executor fader (a grand master executor
/// shows the grand master, which other controls move too).
fn fader_level(show: &Show, st: &EngineState, id: ExecutorId) -> f32 {
    match show.executor(id).map(|e| &e.assignment) {
        Some(crate::Assignment::GrandMaster) => st.grand_master,
        _ => st.fader(id),
    }
}

fn pressed(ev: &InputEvent) -> bool {
    match ev.control {
        Control::Axis { .. } => ev.value.abs() >= 0.5,
        _ => ev.value >= 0.5 || (ev.value > 0.0 && matches!(ev.control, Control::Note { .. })),
    }
}

/// Drives one binding's target from a hardware value.
fn drive(
    show: &Show,
    st: &mut EngineState,
    b: &Binding,
    s: &mut BindState,
    ev: &InputEvent,
    now: f64,
) -> Option<ScreenEvent> {
    let level = ev.value.clamp(0.0, 1.0);
    match &b.target {
        InputTarget::ExecutorFader { slot, page } => {
            let id = exec_for(show, st, *slot, *page)?;
            let console = fader_level(show, st, id);
            if pick_up(b, s, Some(id), console, level) {
                let _ = st.set_fader(show, id, level, now);
                s.sent = Some((Some(id), fader_level(show, st, id)));
            }
            None
        }
        InputTarget::GrandMaster => {
            if pick_up(b, s, None, st.grand_master, level) {
                st.set_grand_master(level);
                s.sent = Some((None, st.grand_master));
            }
            None
        }
        InputTarget::Encoder { index } => {
            let delta = match b.mode {
                InputMode::Rate => {
                    s.rate = if ev.value.abs() < 0.15 { 0.0 } else { ev.value };
                    return None;
                }
                InputMode::RelativeTwos => {
                    let v = ev.raw & 0x7f;
                    (if v >= 64 { v - 128 } else { v }) as f32 * ENCODER_TICK
                }
                InputMode::RelativeSigned => {
                    let v = ev.raw & 0x7f;
                    let n = (v & 0x3f) as f32;
                    (if v & 0x40 != 0 { -n } else { n }) * ENCODER_TICK
                }
                InputMode::RelativeOffset => ((ev.raw & 0x7f) - 64) as f32 * ENCODER_TICK,
                // Absolute knob: the change since the last value is the step.
                _ => ev.value - s.last_hw?,
            };
            (delta != 0.0).then_some(ScreenEvent::Encoder {
                index: *index,
                delta,
            })
        }
        key_target => {
            let mut down = pressed(ev);
            let was = s.last_hw.is_some_and(|v| {
                pressed(&InputEvent {
                    value: v,
                    ..ev.clone()
                })
            });
            if down == was {
                return None; // no edge (a CC button resending, DMX noise)
            }
            if b.mode == InputMode::Toggle {
                if !down {
                    return None;
                }
                s.toggled = !s.toggled;
                down = s.toggled;
            }
            match key_target {
                InputTarget::ExecutorKey { slot, key, page } => {
                    let id = if down {
                        let id = exec_for(show, st, *slot, *page)?;
                        s.held = Some(id);
                        id
                    } else {
                        s.held.take().or_else(|| exec_for(show, st, *slot, *page))?
                    };
                    let _ = st.executor_key(show, id, *key, down, now);
                    None
                }
                InputTarget::PageNext if down => {
                    st.set_page(st.page.saturating_add(1));
                    None
                }
                InputTarget::PagePrev if down => {
                    st.set_page(st.page.saturating_sub(1));
                    None
                }
                InputTarget::Page { page } if down => {
                    st.set_page(*page);
                    None
                }
                InputTarget::Blackout => {
                    // Momentary unless toggled: on while held.
                    st.blackout = down;
                    None
                }
                InputTarget::Key { key } => Some(ScreenEvent::Key {
                    key: key.clone(),
                    pressed: down,
                }),
                _ => None,
            }
        }
    }
}

/// Pickup: a fader without a motor only takes over once it reaches the
/// console level, so a page change or a touch on screen never makes the
/// level jump.
fn pick_up(b: &Binding, s: &BindState, target: Option<ExecutorId>, console: f32, hw: f32) -> bool {
    if !b.pickup() {
        return true;
    }
    // Still holding it: the console shows what this fader last set.
    if let Some((t, v)) = s.sent {
        if t == target && (v - console).abs() < 0.001 {
            return true;
        }
    }
    if (hw - console).abs() <= PICKUP {
        return true;
    }
    // Moved across the console level since the last value.
    s.last_hw
        .is_some_and(|last| (last - console).signum() != (hw - console).signum())
}

/// Level of a target for feedback, 0..1.
fn target_level(show: &Show, st: &EngineState, t: &InputTarget, s: &BindState) -> Option<f32> {
    Some(match t {
        InputTarget::ExecutorFader { slot, page } => exec_for(show, st, *slot, *page)
            .map(|id| fader_level(show, st, id))
            .unwrap_or(0.0),
        InputTarget::GrandMaster => st.grand_master,
        InputTarget::ExecutorKey { slot, page, .. } => {
            let running = exec_for(show, st, *slot, *page)
                .and_then(|id| EngineState::executor_sequence(show, id).ok())
                .and_then(|seq| st.playbacks.get(&seq))
                .is_some_and(|p| p.release.is_none());
            if running {
                1.0
            } else {
                0.0
            }
        }
        InputTarget::Blackout => {
            if st.blackout {
                1.0
            } else {
                0.0
            }
        }
        InputTarget::Page { page } => {
            if st.page == *page {
                1.0
            } else {
                0.0
            }
        }
        InputTarget::Key { .. } if s.toggled => 1.0,
        _ => return None,
    })
}

fn feedback_message(b: &Binding, level: f32) -> Option<Vec<u8>> {
    let profile = profile_for(&b.device);
    let led = profile
        .and_then(|p| p.feedback(&b.control))
        .unwrap_or(FeedbackStyle::Echo);
    let level = level.clamp(0.0, 1.0);
    Some(match (&b.control, led) {
        (Control::Cc { channel, number }, _) => {
            vec![0xb0 | (channel - 1), *number, (level * 127.0).round() as u8]
        }
        (Control::PitchBend { channel }, _) => {
            let v = (level * 16383.0).round() as u16;
            vec![0xe0 | (channel - 1), (v & 0x7f) as u8, (v >> 7) as u8]
        }
        (
            Control::Note { channel, number },
            FeedbackStyle::Led {
                on,
                off,
                channel: c,
            },
        ) => {
            let ch = c.unwrap_or(*channel);
            vec![
                0x90 | (ch - 1),
                *number,
                if level >= 0.5 { on } else { off },
            ]
        }
        (Control::Note { channel, number }, FeedbackStyle::Echo) => {
            vec![
                0x90 | (channel - 1),
                *number,
                if level >= 0.5 { 127 } else { 0 },
            ]
        }
        _ => return None,
    })
}

// ---- device profiles ----------------------------------------------------

/// How a profile lights a control.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FeedbackStyle {
    /// Send the value back on the same message (motor fader, CC LED ring).
    Echo,
    /// Note LED: velocity `on`/`off`, optionally on another channel (APC
    /// mini mk2 sets brightness by channel).
    Led {
        on: u8,
        off: u8,
        channel: Option<u8>,
    },
}

/// Names and feedback for a known controller. Optional: any device works
/// without one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Profile {
    pub id: &'static str,
    pub name: &'static str,
    /// What the device list says it adds.
    pub adds: &'static str,
    #[serde(skip)]
    matches: &'static [&'static str],
}

pub const PROFILES: &[Profile] = &[
    Profile {
        id: "xtouch",
        name: "Behringer X-Touch (MC mode)",
        adds: "Motor faders, key LEDs",
        matches: &["x-touch", "xtouch"],
    },
    Profile {
        id: "apc-mini-mk2",
        name: "Akai APC mini mk2",
        adds: "Pad colours, key LEDs",
        matches: &["apc mini mk2"],
    },
    Profile {
        id: "kontrol-f1",
        name: "Native Instruments Traktor Kontrol F1 (USB HID)",
        adds: "Pad colours, key LEDs, 12-bit faders and knobs",
        // The name pultd's HID bridge gives it; NI's own MIDI mode ports
        // ("Traktor Kontrol F1 - 1 Input") are a different layout.
        matches: &["traktor kontrol f1"],
    },
];

pub fn profile_for(device: &str) -> Option<&'static Profile> {
    let d = device.to_lowercase();
    if d.contains(" - ") && d.contains("kontrol f1") {
        return None;
    }
    PROFILES
        .iter()
        .find(|p| p.matches.iter().any(|m| d.contains(m)))
}

impl Profile {
    /// Feedback the device has for a control, if any.
    pub fn feedback(&self, c: &Control) -> Option<FeedbackStyle> {
        match (self.id, c) {
            // Mackie Control: motor faders on pitch bend 1-9, LEDs on the
            // buttons' own notes (127 on, 0 off).
            ("xtouch", Control::PitchBend { channel: 1..=9 }) => Some(FeedbackStyle::Echo),
            ("xtouch", Control::Note { channel: 1, .. }) => Some(FeedbackStyle::Led {
                on: 127,
                off: 0,
                channel: None,
            }),
            // APC mini mk2: 8x8 pads (notes 0-63) take a colour as velocity
            // on channel 7 (full brightness); 21 = green. Track and scene
            // buttons (100-107, 112-119) are single-colour: 1 on, 0 off.
            (
                "apc-mini-mk2",
                Control::Note {
                    channel: 1,
                    number: 0..=63,
                },
            ) => Some(FeedbackStyle::Led {
                on: 21,
                off: 0,
                channel: Some(7),
            }),
            (
                "apc-mini-mk2",
                Control::Note {
                    channel: 1,
                    number: 100..=107 | 112..=119,
                },
            ) => Some(FeedbackStyle::Led {
                on: 1,
                off: 0,
                channel: None,
            }),
            // Kontrol F1 through pultd's HID bridge: pads lit amber, dim
            // white when off; button LEDs by brightness (velocity).
            (
                "kontrol-f1",
                Control::Note {
                    channel: 1,
                    number: 0..=15,
                },
            ) => Some(FeedbackStyle::Led {
                on: 127,
                off: 8,
                channel: None,
            }),
            (
                "kontrol-f1",
                Control::Note {
                    channel: 1,
                    number: 16..=23 | 29..=32,
                },
            ) => Some(FeedbackStyle::Led {
                on: 127,
                off: 0,
                channel: None,
            }),
            _ => None,
        }
    }

    /// The control's name on the hardware.
    pub fn name(&self, c: &Control) -> Option<String> {
        Some(match (self.id, c) {
            ("xtouch", Control::PitchBend { channel: 9 }) => "Main fader".into(),
            ("xtouch", Control::PitchBend { channel }) => format!("Fader {channel}"),
            (
                "xtouch",
                Control::Cc {
                    channel: 1,
                    number: n @ 16..=23,
                },
            ) => {
                format!("Encoder {}", n - 15)
            }
            (
                "xtouch",
                Control::Note {
                    channel: 1,
                    number: n @ 0..=7,
                },
            ) => format!("Rec {}", n + 1),
            (
                "xtouch",
                Control::Note {
                    channel: 1,
                    number: n @ 8..=15,
                },
            ) => format!("Solo {}", n - 7),
            (
                "xtouch",
                Control::Note {
                    channel: 1,
                    number: n @ 16..=23,
                },
            ) => format!("Mute {}", n - 15),
            (
                "xtouch",
                Control::Note {
                    channel: 1,
                    number: n @ 24..=31,
                },
            ) => {
                format!("Select {}", n - 23)
            }
            (
                "apc-mini-mk2",
                Control::Note {
                    channel: 1,
                    number: n @ 0..=63,
                },
            ) => {
                // Pads count from the bottom left, as printed.
                format!("Pad {}.{}", n / 8 + 1, n % 8 + 1)
            }
            (
                "apc-mini-mk2",
                Control::Cc {
                    channel: 1,
                    number: 56,
                },
            ) => "Master fader".into(),
            (
                "apc-mini-mk2",
                Control::Cc {
                    channel: 1,
                    number: n @ 48..=55,
                },
            ) => {
                format!("Fader {}", n - 47)
            }
            (
                "apc-mini-mk2",
                Control::Note {
                    channel: 1,
                    number: n @ 100..=107,
                },
            ) => {
                format!("Track {}", n - 99)
            }
            (
                "apc-mini-mk2",
                Control::Note {
                    channel: 1,
                    number: n @ 112..=119,
                },
            ) => {
                format!("Scene {}", n - 111)
            }
            (
                "apc-mini-mk2",
                Control::Note {
                    channel: 1,
                    number: 122,
                },
            ) => "Shift".into(),
            // Pads count row by row from the top left, as on the F1.
            (
                "kontrol-f1",
                Control::Note {
                    channel: 1,
                    number: n @ 0..=15,
                },
            ) => format!("Pad {}", n + 1),
            (
                "kontrol-f1",
                Control::Note {
                    channel: 1,
                    number: n @ 16..=24,
                },
            ) => [
                "Sync",
                "Quant",
                "Capture",
                "Shift",
                "Reverse",
                "Type",
                "Size",
                "Browse",
                "Encoder push",
            ][*n as usize - 16]
                .into(),
            (
                "kontrol-f1",
                Control::Note {
                    channel: 1,
                    number: n @ 29..=32,
                },
            ) => format!("Stop {}", n - 28),
            (
                "kontrol-f1",
                Control::Cc {
                    channel: 1,
                    number: 1,
                },
            ) => "Encoder".into(),
            ("kontrol-f1", Control::PitchBend { channel: c @ 1..=4 }) => format!("Knob {c}"),
            ("kontrol-f1", Control::PitchBend { channel: c @ 5..=8 }) => {
                format!("Fader {}", c - 4)
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::sample_show;

    fn bind(control: Control, target: InputTarget) -> Binding {
        Binding {
            device: "nano".into(),
            control,
            target,
            mode: InputMode::Auto,
            feedback: None,
            name: None,
        }
    }

    fn cc(n: u8, v: u8) -> InputEvent {
        InputEvent::from_midi("nano", &[0xb0, n, v]).unwrap()
    }

    fn first_exec(show: &Show) -> (u16, ExecutorId) {
        let e = show
            .executors
            .iter()
            .find(|e| e.page == 1 && matches!(e.assignment, crate::Assignment::Sequence(_)))
            .unwrap();
        (e.slot, e.id)
    }

    #[test]
    fn parses_midi() {
        let e = InputEvent::from_midi("d", &[0x91, 60, 100]).unwrap();
        assert_eq!(
            e.control,
            Control::Note {
                channel: 2,
                number: 60
            }
        );
        assert!(e.value > 0.7);
        let off = InputEvent::from_midi("d", &[0x81, 60, 64]).unwrap();
        assert_eq!(off.value, 0.0);
        let pb = InputEvent::from_midi("d", &[0xe0, 0x7f, 0x7f]).unwrap();
        assert_eq!(pb.value, 1.0);
        assert!(InputEvent::from_midi("d", &[0xf8]).is_none());
    }

    #[test]
    fn fader_picks_up_at_console_level() {
        let show = sample_show();
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let (slot, id) = first_exec(&show);
        let b = vec![bind(
            Control::Cc {
                channel: 1,
                number: 0,
            },
            InputTarget::ExecutorFader { slot, page: None },
        )];
        let mut rt = InputRuntime::default();
        st.set_fader(&show, id, 0.5, 0.0).unwrap();
        // Hardware at 0 does nothing.
        rt.event(&show, &b, &mut st, &cc(0, 0), 0.0);
        rt.event(&show, &b, &mut st, &cc(0, 30), 0.0);
        assert_eq!(st.fader(id), 0.5);
        // Crossing 50 % picks it up.
        rt.event(&show, &b, &mut st, &cc(0, 80), 0.0);
        assert!((st.fader(id) - 80.0 / 127.0).abs() < 1e-4);
        rt.event(&show, &b, &mut st, &cc(0, 100), 0.0);
        assert!((st.fader(id) - 100.0 / 127.0).abs() < 1e-4);
        // Someone moves it on screen: the hardware has to pick up again.
        st.set_fader(&show, id, 0.2, 0.0).unwrap();
        rt.event(&show, &b, &mut st, &cc(0, 110), 0.0);
        assert_eq!(st.fader(id), 0.2);
    }

    #[test]
    fn key_acts_on_edges_only() {
        let show = sample_show();
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let (slot, _) = first_exec(&show);
        let b = vec![bind(
            Control::Cc {
                channel: 1,
                number: 32,
            },
            InputTarget::ExecutorKey {
                slot,
                key: 0,
                page: None,
            },
        )];
        let mut rt = InputRuntime::default();
        rt.event(&show, &b, &mut st, &cc(32, 127), 0.0);
        let after_one = st.playbacks.values().next().map(|p| p.cue);
        assert_eq!(after_one, Some(0));
        // A repeated "pressed" value is not a second press.
        rt.event(&show, &b, &mut st, &cc(32, 127), 0.1);
        assert_eq!(st.playbacks.values().next().map(|p| p.cue), Some(0));
        rt.event(&show, &b, &mut st, &cc(32, 0), 0.2);
        rt.event(&show, &b, &mut st, &cc(32, 127), 0.3);
        assert_eq!(st.playbacks.values().next().map(|p| p.cue), Some(1));
    }

    #[test]
    fn screen_keys_and_encoders() {
        let show = sample_show();
        let mut st = EngineState::default();
        let mut b = vec![
            bind(
                Control::Note {
                    channel: 1,
                    number: 1,
                },
                InputTarget::Key {
                    key: "Please".into(),
                },
            ),
            bind(
                Control::Cc {
                    channel: 1,
                    number: 16,
                },
                InputTarget::Encoder { index: 1 },
            ),
        ];
        let mut rt = InputRuntime::default();
        let ev = InputEvent::from_midi("nano", &[0x90, 1, 127]).unwrap();
        assert_eq!(
            rt.event(&show, &b, &mut st, &ev, 0.0),
            vec![ScreenEvent::Key {
                key: "Please".into(),
                pressed: true
            }]
        );
        // Absolute knob: first value only sets the reference.
        assert!(rt.event(&show, &b, &mut st, &cc(16, 64), 0.0).is_empty());
        let r = rt.event(&show, &b, &mut st, &cc(16, 70), 0.0);
        assert!(
            matches!(r[0], ScreenEvent::Encoder { index: 1, delta } if (delta - 6.0 / 127.0).abs() < 1e-5)
        );
        b[1].mode = InputMode::RelativeTwos;
        let r = rt.event(&show, &b, &mut st, &cc(16, 127), 0.0);
        assert_eq!(
            r,
            vec![ScreenEvent::Encoder {
                index: 1,
                delta: -ENCODER_TICK
            }]
        );
        b[1].mode = InputMode::RelativeSigned;
        let r = rt.event(&show, &b, &mut st, &cc(16, 66), 0.0);
        assert_eq!(
            r,
            vec![ScreenEvent::Encoder {
                index: 1,
                delta: -2.0 * ENCODER_TICK
            }]
        );
    }

    #[test]
    fn learn_detects_controls() {
        let show = sample_show();
        let mut st = EngineState::default();
        let mut rt = InputRuntime::default();
        rt.learn(true);
        for v in [1, 1, 2, 1] {
            rt.event(&show, &[], &mut st, &cc(16, v), 0.0);
        }
        assert_eq!(rt.learned.as_ref().unwrap().mode, InputMode::RelativeTwos);
        rt.learn(true);
        for v in [10, 20, 40, 90] {
            rt.event(&show, &[], &mut st, &cc(4, v), 0.0);
        }
        let l = rt.learned.as_ref().unwrap();
        assert_eq!((l.detected, l.min, l.max), ("fader", 10, 90));
        // A note-off alone does not start learning.
        rt.learn(true);
        rt.event(
            &show,
            &[],
            &mut st,
            &InputEvent::from_midi("x", &[0x80, 5, 0]).unwrap(),
            0.0,
        );
        assert!(rt.learned.is_none());
    }

    #[test]
    fn dmx_only_reports_changes() {
        let mut rt = InputRuntime::default();
        assert!(rt.dmx("Art-Net", 0, &[0, 10, 20]).is_empty());
        let ev = rt.dmx("Art-Net", 0, &[0, 11, 20]);
        assert_eq!(ev.len(), 1);
        assert_eq!(
            ev[0].control,
            Control::Dmx {
                universe: 0,
                channel: 2
            }
        );
    }

    #[test]
    fn feedback_for_profiles() {
        let show = sample_show();
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let (slot, id) = first_exec(&show);
        let b = vec![Binding {
            device: "X-Touch INT".into(),
            ..bind(
                Control::PitchBend { channel: 1 },
                InputTarget::ExecutorFader { slot, page: None },
            )
        }];
        assert!(b[0].feedback_on() && !b[0].pickup());
        st.set_fader(&show, id, 1.0, 0.0).unwrap();
        let mut rt = InputRuntime::default();
        let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
        assert_eq!(fb[0].midi, vec![0xe0, 0x7f, 0x7f]);
        // Unchanged: nothing more is sent.
        assert!(rt.tick(&show, &b, &st, 0.02, &|_| true).1.is_empty());
        // No profile: no feedback, faders pick up.
        let nano = bind(
            Control::Cc {
                channel: 1,
                number: 0,
            },
            InputTarget::GrandMaster,
        );
        assert!(!nano.feedback_on() && nano.pickup());
    }
}
