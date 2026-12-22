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
use std::collections::{BTreeMap, BTreeSet};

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
    /// Controller rings: per device, the box of button executors its pads
    /// play (like Ableton's session ring).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rings: Vec<Ring>,
    /// Button executors per row of the button grid (default
    /// [`BUTTON_GRID`]): rings move over it and Button executors windows
    /// wide enough show it row by row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button_grid: Option<u16>,
    /// First executor of the surface rings move on (the touch button
    /// page; default [`RING_FIRST`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ring_first: Option<u16>,
    /// Rings turned off: ring pads do nothing, the pads play what else
    /// they are bound to (their surface's executors).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rings_off: bool,
}

/// First button executor slot (as `pult_core::BUTTON_SLOT`).
pub const RING_FIRST: u16 = 101;
/// Default button grid width.
pub const BUTTON_GRID: u16 = 8;
/// Highest slot a ring reaches.
const RING_LAST: u16 = 9999;

/// Where a ring sits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RingArea {
    /// On the button grid (101 and up).
    #[default]
    Buttons,
    /// On the fader executors: a column per executor, a row per key.
    Faders,
}

/// One device's ring. On the buttons: `cols` x `rows` button executors
/// starting at `origin` (top left) on the button grid; pad n (0-based,
/// row by row) plays `origin + (n / cols) * grid + n % cols`. On the
/// faders: `cols` fader executors from slot `origin`; pad n plays key
/// `n / cols` of executor `origin + n % cols`. Always on the current page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ring {
    pub device: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub area: RingArea,
    pub origin: u16,
    pub cols: u16,
    pub rows: u16,
    /// First fader executor the device's ring faders play: the ring's
    /// slot while it is on the faders, where it was last on them while it
    /// is on the buttons (1 if never).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faders: Option<u16>,
    /// "#rrggbb"; the UI picks one by order when it is left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Fader executor slots a ring can cover (slots below the buttons).
pub const FADER_LAST: u16 = RING_FIRST - 1;
/// Keys an executor has at most (rows of a ring on the faders).
pub const EXEC_KEYS: u16 = 4;

impl Ring {
    pub fn new(device: &str, first: u16) -> Ring {
        Ring {
            device: device.to_string(),
            area: RingArea::Buttons,
            origin: first,
            cols: 4,
            rows: 4,
            faders: None,
            color: None,
        }
    }
    /// The slot pad `index` plays, if the pad is inside the ring.
    pub fn slot(&self, index: u16, grid: u16) -> Option<u16> {
        self.pad(index, grid).map(|(slot, _)| slot)
    }
    /// Slot and executor key pad `index` plays, if inside the ring (on
    /// the faders, rows past the executor's keys play nothing).
    pub fn pad(&self, index: u16, grid: u16) -> Option<(u16, usize)> {
        let cols = self.cols.max(1);
        if index >= cols * self.rows.max(1) {
            return None;
        }
        let (row, col) = (index / cols, index % cols);
        match self.area {
            RingArea::Faders => {
                let slot = self.origin + col;
                (row < EXEC_KEYS && slot <= FADER_LAST).then_some((slot, row as usize))
            }
            RingArea::Buttons => {
                let s = self.origin as u32 + row as u32 * grid as u32 + col as u32;
                u16::try_from(s).ok().map(|s| (s, 0))
            }
        }
    }
    /// The fader executor the ring's fader `index` plays.
    pub fn fader_slot(&self, index: u16) -> Option<u16> {
        let first = match self.area {
            RingArea::Faders => self.origin,
            RingArea::Buttons => self.faders.unwrap_or(1),
        };
        let slot = first + index;
        (slot <= FADER_LAST).then_some(slot)
    }
    /// Fader origin kept on the faders: 1 to the last slot that fits it.
    pub fn place_faders(slot: i32, cols: u16) -> u16 {
        slot.clamp(1, (FADER_LAST as i32 - cols as i32 + 1).max(1)) as u16
    }
    /// Normalised: origin on its area, `faders` follows a ring on the faders.
    pub fn tidy(mut self, grid: u16, first: u16) -> Ring {
        self.cols = self.cols.clamp(1, 16);
        self.rows = self.rows.clamp(1, 16);
        match self.area {
            RingArea::Faders => {
                self.origin = Ring::place_faders(self.origin as i32, self.cols);
                self.faders = Some(self.origin);
            }
            RingArea::Buttons => {
                self.cols = self.cols.min(grid);
                let i = self.origin.max(first) as i32 - first as i32;
                let g = grid.max(1) as i32;
                self.origin = Ring::place(i / g, i % g, self.cols, grid, first);
            }
        }
        self
    }
    /// The ring moved by `dx` columns and `dy` rows, kept on the grid:
    /// at or after 101, whole width inside a grid row.
    pub fn moved(&self, dx: i32, dy: i32, grid: u16, first: u16) -> u16 {
        if self.area == RingArea::Faders {
            return Ring::place_faders(self.origin as i32 + dx, self.cols);
        }
        let g = grid.max(1) as i32;
        let i = self.origin as i32 - first as i32;
        let (row, col) = (i.div_euclid(g), i.rem_euclid(g));
        Ring::place(row + dy, col + dx, self.cols, grid, first)
    }
    /// Origin for top left `row`, `col` (0-based from 101), clamped.
    pub fn place(row: i32, col: i32, cols: u16, grid: u16, first: u16) -> u16 {
        let g = grid.max(1) as i32;
        let col = col.clamp(0, (g - cols.min(grid) as i32).max(0));
        let max_row = (RING_LAST as i32 - first as i32) / g;
        let row = row.clamp(0, max_row);
        (first as i32 + row * g + col) as u16
    }
}

impl InputConfig {
    pub fn is_empty(&self) -> bool {
        self == &InputConfig::default()
    }
    pub fn grid(&self) -> u16 {
        self.button_grid.unwrap_or(BUTTON_GRID).clamp(1, 32)
    }
    /// First executor of the surface rings move on.
    pub fn first(&self) -> u16 {
        self.ring_first.unwrap_or(RING_FIRST).max(1)
    }
    /// `device`'s ring (a 4 x 4 one at 101 if none is set up yet).
    pub fn ring(&self, device: &str) -> Ring {
        self.rings
            .iter()
            .find(|r| r.device == device)
            .cloned()
            .unwrap_or_else(|| Ring::new(device, self.first()))
    }
    /// Sets `device`'s ring, adding it if it has none.
    pub fn put_ring(&mut self, ring: Ring) {
        match self.rings.iter_mut().find(|r| r.device == ring.device) {
            Some(r) => *r = ring,
            None => self.rings.push(ring),
        }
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
    /// A second function of the executor at `slot` (a strip knob): the
    /// Speed or Rate of its sequence. Endless encoders turn it (relative
    /// modes), knobs and faders pick up.
    ExecutorKnob {
        slot: u16,
        func: crate::model::KnobFunction,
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
    /// attribute it is on. Index 0 is the focused value: whatever value was
    /// tapped last on the screen (a browse knob reaches every value).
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
    /// Pad `index` (0-based, row by row) of this device's ring: the key
    /// of the button executor under it on the current page.
    RingPad {
        index: u16,
    },
    /// Fader `index` (0-based) of this device's ring: the fader executor
    /// under the ring's column `index` while it is on the faders, else
    /// where it was last on them.
    RingFader {
        index: u16,
    },
    /// Moves this device's ring by `cols` columns and `rows` rows.
    RingMove {
        #[serde(default)]
        cols: i16,
        #[serde(default)]
        rows: i16,
    },
    /// Pads mode: switches this device's pads between their ring
    /// bindings and their other bindings. A tap latches, a hold is
    /// momentary (on while held).
    PadsMode,
    /// Encoders mode: knobs with an encoder set for it (Binding.alt) turn
    /// the programmer's encoder bar instead of their executor. One mode
    /// for all devices. A tap latches, a hold is momentary.
    EncodersMode,
    /// Does nothing: a knob switched off in Encoders mode (the rest of
    /// its bank turns the encoder bar, this one leaves its executor alone).
    Nothing,
}

impl InputTarget {
    /// Targets the screen handles (command line, encoder bar).
    pub fn is_screen(&self) -> bool {
        matches!(self, InputTarget::Encoder { .. } | InputTarget::Key { .. })
    }
    /// Plays an executor (by slot): these come from surfaces.
    pub fn is_executor(&self) -> bool {
        matches!(
            self,
            InputTarget::ExecutorFader { .. }
                | InputTarget::ExecutorKnob { .. }
                | InputTarget::ExecutorKey { .. }
        )
    }
    pub fn is_ring_pad(&self) -> bool {
        matches!(self, InputTarget::RingPad { .. })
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
    /// A touch-sensitive fader's touch message (learned in Input mapping):
    /// pressed = hand on, released = let go (executor On release). Profiles
    /// that know their touch notes (X-Touch) need none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub touch: Option<Control>,
    /// Hardware name of the control, e.g. "Fader 1" (from the profile or
    /// typed in).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Made by a controller layout (Menu > Controllers, its id): applying
    /// the layout again replaces these and leaves hand-made ones alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    /// Its section's colour in the controller layout: RGB pads show it
    /// (faint = in that section, mid = assigned, full = playing); other
    /// LEDs light faintly instead of off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    /// Learned travel of a fader or knob (Menu > Controllers, Learn range):
    /// at or below `[0]` counts as 0, at or above `[1]` as full, in between
    /// stretched. For controls that stop short of their ends or jitter there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<[f32; 2]>,
    /// How the LED ring around this encoder/knob is reached. `None` =
    /// what the device's profile knows (Auto), else no ring.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ring: Option<RingOut>,
    /// What the control does while Encoders mode is on (an encoder bar
    /// encoder); None = it keeps its target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<InputTarget>,
}

/// How Pult talks to an encoder's LED ring. What the ring shows comes
/// from the executor function (see [`RingLook`]), not from the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RingOut {
    /// No ring.
    None,
    /// 0-127 back on the control's own CC; the device draws the ring in
    /// its own style (dot or fill, set on the device).
    Value,
    /// Mackie Control V-Pot ring: CC + 32 with the ring mode bits, so
    /// Pult switches dot / fill / centre itself.
    Mackie,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    v == &T::default()
}

impl Binding {
    pub fn feedback_on(&self) -> bool {
        self.feedback.unwrap_or_else(|| {
            self.ring_out() != RingOut::None
                || profile_for(&self.device).is_some_and(|p| p.feedback(&self.control).is_some())
        })
    }
    /// The ring this control has: its own setting, else the profile's.
    pub fn ring_out(&self) -> RingOut {
        self.ring.unwrap_or_else(|| {
            profile_for(&self.device)
                .and_then(|p| p.ring_out(&self.control))
                .unwrap_or(RingOut::None)
        })
    }
    /// Faders without feedback (no motor) pick up.
    pub fn pickup(&self) -> bool {
        !self.feedback_on()
    }
    /// `ev` with its value stretched over the learned range (absolute
    /// controls only; relative encoders and buttons pass as they are).
    pub fn ranged(&self, ev: &InputEvent) -> InputEvent {
        let mut e = ev.clone();
        if let (Some([lo, hi]), InputMode::Auto) = (self.range, self.mode) {
            if hi > lo {
                e.value = ((ev.value - lo) / (hi - lo)).clamp(0.0, 1.0);
            }
        }
        e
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
    /// An executor key or ring pad pressed while a command is typed:
    /// the screen completes the command with these words ("Executor
    /// 1.105"), as a tap on the executor would.
    Object {
        text: String,
    },
    /// An executor key with MA3's Select function: the screen selects that
    /// executor (and so its sequence).
    Select {
        executor: crate::model::ExecutorId,
    },
    /// An executor key with MA3's Load or Goto function: the screen opens
    /// the list of the sequence's cues; a pick loads it (`goto`: plays it).
    CueList {
        executor: crate::model::ExecutorId,
        goto: bool,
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
    /// `mode` is certain. The first messages of a CC can't tell a knob
    /// from an endless encoder, nor (turned one way only) which kind.
    pub settled: bool,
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
    /// Index of the binding that took the last press, so the release
    /// reaches it even if pads mode changed in between.
    held_by: Option<usize>,
    /// Executor key the held ring pad pressed.
    held_key: usize,
    /// The press went to the command line: its release does nothing.
    named: bool,
    /// A turn fired a key function: the ring flashes that side (right =
    /// true) for `flash_left` seconds.
    flash_right: bool,
    flash_left: f32,
    /// Level this (absolute) control itself set, until it is sent back.
    /// Not while it moves (the motor would lag behind the hand), but once
    /// it rests or is let go. A fader that reports touch gets the hand's own
    /// position all along: let go, a Mackie fader drives to the last
    /// position it was sent, before Pult can answer the release.
    echo: Option<f32>,
    /// Seconds until the control counts as resting.
    settle: f32,
    /// Seconds its motor may still travel to a level the console sent.
    motor_left: f32,
}

/// Pads mode of one device.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct PadsState {
    /// Tapped on: stays on.
    pub latched: bool,
    /// Pads mode key held down.
    pub held: bool,
    #[serde(skip)]
    pressed_at: f64,
    /// A ring pad was played while the key was held: a hold, not a tap.
    #[serde(skip)]
    used: bool,
}

impl PadsState {
    pub fn on(&self) -> bool {
        self.latched || self.held
    }
}

/// Shorter than this is a tap of the pads mode key (latches).
const TAP_SECONDS: f64 = 0.35;

/// A touch that moves its fader less than this (share of the travel) is
/// still a tap: a finger landing on a motor fader nudges it a little.
const TAP_TRAVEL: f32 = 0.02;

/// One touch of a touch-sensitive fader, to tell taps from drags.
#[derive(Debug, Default)]
struct FaderTouch {
    down_at: f64,
    /// Where its first report of this touch said it is. Not the last
    /// position before: the motor may have moved it without a report.
    from: Option<f32>,
    moved: bool,
    /// When the tap before this one ended, if it was a tap.
    tapped_at: Option<f64>,
}

impl FaderTouch {
    fn down(&mut self, now: f64) {
        self.tapped_at = self.tapped_at.filter(|t| now - t < TAP_SECONDS);
        self.down_at = now;
        self.from = None;
        self.moved = false;
    }
    fn at(&mut self, pos: f32) {
        let from = *self.from.get_or_insert(pos);
        self.moved |= (pos - from).abs() > TAP_TRAVEL;
    }
    /// The hand left it: true on the second of two quick taps.
    fn up(&mut self, now: f64) -> bool {
        let tap = !self.moved && now - self.down_at < TAP_SECONDS;
        let double = tap && self.tapped_at.is_some();
        self.tapped_at = (tap && !double).then_some(now);
        double
    }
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
    /// Controls lock (Lock pop-up, MA3 desk lock): hardware moves do
    /// nothing in the console. Positions are still tracked, so a fader
    /// moved while locked picks up again; a key held when the lock came
    /// still gets its release.
    pub locked: bool,
    pub learned: Option<Learned>,
    learn_values: Vec<i32>,
    /// Motor faders a hand is on, for devices that say so.
    touched: BTreeSet<(String, Control)>,
    /// The current or last touch of each of those faders.
    touches: BTreeMap<(String, Control), FaderTouch>,
    /// Devices that reported a fader touch so far.
    touch_seen: BTreeSet<String>,
    /// Devices that sent something.
    pub seen: BTreeMap<String, DeviceSeen>,
    /// Last DMX seen per (device, universe), to only act on changes.
    dmx: BTreeMap<(String, u16), Vec<u8>>,
    /// Command key lights, by key label, from the screen with controller
    /// input on (it knows the command line). Keys bound to a controller
    /// show these.
    pub key_lights: BTreeMap<String, Light>,
    /// Seconds of ticks, for blinking.
    clock: f64,
    /// Display message last sent per device, so only changes go out.
    displays: BTreeMap<String, Vec<u8>>,
    /// Pads mode per device.
    pub pads: BTreeMap<String, PadsState>,
    /// Encoders mode (all devices): knobs with `alt` turn the encoder bar.
    pub encoders: PadsState,
    /// Encoder bar encoders (1-6) whose attribute has a value in the
    /// programmer, as the screen with controller input on says: their
    /// rings blink in Encoders mode.
    pub encoders_marked: Vec<u8>,
    /// 0..1 while the rings charge up after Encoders mode turns on.
    charge: f32,
    /// A command is typed on the screen with controller input on (Store,
    /// Move, Label …): executor keys and ring pads name their executor
    /// for it instead of pressing it.
    pub typing: bool,
    /// Ring moves asked for by controls (device, columns, rows); the
    /// engine applies them to the show and clears this.
    pub ring_moves: Vec<(String, i16, i16)>,
    /// Last value and time (engine seconds) of every control that moved
    /// (not DMX), so screens can light the control up (Menu > Controllers).
    pub hw: BTreeMap<(String, Control), (f32, f64)>,
    /// Menu > Controllers is open: controller input does nothing in the
    /// console, and the controls show the editor's lights instead.
    edit: Vec<EditLight>,
    /// Seconds the editor's lights stay without a refresh (a closed or
    /// crashed screen must not leave the controller dead).
    edit_left: f32,
    edit_sent: BTreeMap<(String, Control), Vec<u8>>,
    /// Lights the editor lit, to turn off when it closes.
    edit_off: Vec<(String, Control)>,
    /// A pop-up opened from this executor is open on the screen: its
    /// controls work the pop-up instead (turn = list cursor, key = pick)
    /// until it closes. Pult rule, not MA3 (MA3 has its screen encoder).
    grab: Option<ExecutorId>,
    /// Seconds the grab stays without a refresh (a closed or crashed screen
    /// must not leave the executor dead).
    grab_left: f32,
}

/// One control's light while Menu > Controllers is open: its section
/// colour (RGB pads show it, others light dim), selected ones blink.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditLight {
    pub device: String,
    pub control: Control,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(default)]
    pub selected: bool,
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

    /// Menu > Controllers is open (and refreshed in the last 5 s).
    pub fn editing(&self) -> bool {
        self.edit_left > 0.0
    }

    /// The editor's lights (None = editor closed): controller input stops
    /// acting until it closes or stops refreshing for 5 s.
    pub fn set_edit(&mut self, lights: Option<Vec<EditLight>>) {
        match lights {
            Some(l) => {
                let keep: Vec<(String, Control)> = l
                    .iter()
                    .map(|e| (e.device.clone(), e.control.clone()))
                    .collect();
                for k in self.edit_sent.keys() {
                    if !keep.contains(k) {
                        self.edit_off.push(k.clone());
                    }
                }
                self.edit_sent.retain(|k, _| keep.contains(k));
                self.edit = l;
                self.edit_left = 5.0;
            }
            None => self.end_edit(),
        }
    }

    /// A pop-up opened from executor `exec` is open (None = closed): that
    /// executor's controls work the pop-up. Refresh within 5 s.
    pub fn set_grab(&mut self, exec: Option<ExecutorId>) {
        self.grab = exec;
        self.grab_left = if exec.is_some() { 5.0 } else { 0.0 };
    }

    /// The executor whose controls work an open pop-up.
    pub fn grabbed(&self) -> Option<ExecutorId> {
        self.grab.filter(|_| self.grab_left > 0.0)
    }

    fn end_edit(&mut self) {
        let devices: Vec<String> = self.edit.iter().map(|e| e.device.clone()).collect();
        self.edit_off.extend(self.edit_sent.keys().cloned());
        self.edit_sent.clear();
        self.edit.clear();
        self.edit_left = 0.0;
        for d in devices {
            self.resend(&d);
        }
    }

    /// Forget feedback sent to `device` so everything is sent again (it
    /// was just plugged in).
    pub fn resend(&mut self, device: &str) {
        for ((d, _), s) in self.states.iter_mut() {
            if d == device {
                s.fb = None;
            }
        }
        self.displays.remove(device);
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

    /// A hand moved this, not a motor fader reporting where it passes.
    pub fn by_hand(&self, ev: &InputEvent) -> bool {
        let key = (ev.device.clone(), ev.control.clone());
        self.touched.contains(&key) || !self.states.get(&key).is_some_and(|s| s.motor_left > 0.0)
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
        if kind != "dmx" {
            self.hw
                .insert((ev.device.clone(), ev.control.clone()), (ev.value, now));
        }
        let key = (ev.device.clone(), ev.control.clone());
        // A fader's touch message: learned on its binding, else the profile's.
        let learned_touch = bindings
            .iter()
            .find(|b| b.device == ev.device && b.touch.as_ref() == Some(&ev.control))
            .map(|b| b.control.clone());
        let profile_touch = || {
            profile_for(&ev.device)
                .and_then(|p| p.touched_fader(&ev.control))
                .filter(|_| {
                    !bindings
                        .iter()
                        .any(|b| b.device == ev.device && b.control == ev.control)
                })
        };
        if let Some(fader) = learned_touch.or_else(profile_touch) {
            let fader = (ev.device.clone(), fader);
            self.touch_seen.insert(ev.device.clone());
            if pressed(ev) {
                if self.touched.insert(fader.clone()) {
                    self.touches.entry(fader).or_default().down(now);
                }
            } else {
                if let Some(s) = self.states.get_mut(&fader) {
                    // Let go in mid-move: until the last position reaches
                    // it, it drives back to the one before. Not a hand.
                    if s.settle > 0.0 {
                        s.motor_left = s.motor_left.max(RELEASE_PULL);
                    }
                    s.settle = 0.0;
                }
                let double = self.touches.get_mut(&fader).is_some_and(|t| t.up(now));
                if self.touched.remove(&fader) && !self.learning {
                    // Taps are an action, so not while locked or being set up.
                    let double = double && !self.locked && !self.editing();
                    self.let_go(show, bindings, st, &fader, double, now);
                }
            }
            return vec![];
        }
        if self.touched.contains(&key) {
            self.touches.entry(key.clone()).or_default().at(ev.value);
        }
        if self.learning {
            self.learn_event(ev);
            return vec![];
        }
        // Menu > Controllers open: the hardware only shows up there.
        if self.editing() {
            return vec![];
        }
        if self.locked {
            let held = self.states.get(&key).and_then(|s| s.held_by).is_some();
            if pressed(ev) || !held {
                self.states.entry(key).or_default().last_hw = Some(ev.value);
                return vec![];
            }
        }
        // The motor reports where it passes (or stops a little short): that
        // is not a hand moving the fader.
        if self.touch_seen.contains(&ev.device)
            && !self.touched.contains(&key)
            && self.states.get(&key).is_some_and(|s| s.motor_left > 0.0)
        {
            return vec![];
        }
        let mut out = Vec::new();
        let touch_dev = self.touch_seen.contains(&ev.device);
        let touched = self.touched.contains(&key);
        let held_by = self.states.get(&key).and_then(|s| s.held_by);
        let releasing = !pressed(ev);
        let ring_on = !show.input.rings_off && self.ring_on(bindings, &ev.device);
        let mut list: Vec<usize> = Vec::new();
        for (i, b) in bindings.iter().enumerate() {
            if b.device != ev.device || b.control != ev.control {
                continue;
            }
            // A release goes to the binding that took the press.
            if releasing && held_by.is_some() {
                if held_by == Some(i) {
                    list.push(i);
                }
                continue;
            }
            if active(bindings, b, ring_on) {
                list.push(i);
            }
        }
        if releasing && held_by.is_some() && list.is_empty() {
            // The bindings changed since the press: release whatever is active.
            list = (0..bindings.len())
                .filter(|&i| {
                    let b = &bindings[i];
                    b.device == ev.device && b.control == ev.control && active(bindings, b, ring_on)
                })
                .collect();
        }
        let n = list.len();
        for (k, i) in list.into_iter().enumerate() {
            let b = &bindings[i];
            let last = k + 1 == n;
            match &b.target {
                InputTarget::PadsMode => {
                    let was = self.states.get(&key).and_then(|s| s.last_hw);
                    if let Some(down) = edge(ev, was) {
                        let p = self.pads.entry(ev.device.clone()).or_default();
                        if down {
                            p.held = true;
                            p.used = false;
                            p.pressed_at = now;
                        } else {
                            p.held = false;
                            if !p.used && now - p.pressed_at < TAP_SECONDS {
                                p.latched = !p.latched;
                            }
                        }
                    }
                }
                InputTarget::EncodersMode => {
                    let was = self.states.get(&key).and_then(|s| s.last_hw);
                    if let Some(down) = edge(ev, was) {
                        let p = &mut self.encoders;
                        if down {
                            p.held = true;
                            p.used = false;
                            p.pressed_at = now;
                        } else {
                            p.held = false;
                            if !p.used && now - p.pressed_at < TAP_SECONDS {
                                p.latched = !p.latched;
                            }
                        }
                    }
                }
                InputTarget::RingMove { cols, rows } => {
                    let was = self.states.get(&key).and_then(|s| s.last_hw);
                    if edge(ev, was) == Some(true) {
                        self.ring_moves.push((ev.device.clone(), *cols, *rows));
                    }
                }
                _ => {
                    // Encoders mode: the knob turns its encoder instead.
                    let alt;
                    let b = match &b.alt {
                        Some(t) if self.encoders.on() => {
                            self.encoders.used |= self.encoders.held;
                            alt = Binding {
                                target: t.clone(),
                                alt: None,
                                ..b.clone()
                            };
                            &alt
                        }
                        _ => b,
                    };
                    let s = self.states.entry(key.clone()).or_default();
                    let had = s.held_by;
                    let was_down = s.last_hw.is_some_and(|v| v >= 0.5);
                    let grabbed = self.grab.filter(|_| self.grab_left > 0.0);
                    let e = match grabbed
                        .filter(|&g| exec_of(show, st, &ev.device, &b.target) == Some(g))
                    {
                        Some(_) => drive_popup(b, s, &b.ranged(ev)),
                        None => drive(show, st, b, s, &b.ranged(ev), now, self.typing),
                    };
                    if let Some(e) = e {
                        out.push(e);
                    }
                    // A fader that says when the hand is on it rests as
                    // soon as it is let go: a last report after the touch
                    // ends must not hold back the motor (Moriz 17 Dec).
                    s.settle = if touch_dev && !touched { 0.0 } else { SETTLE };
                    if pressed(ev) && !was_down {
                        s.held_by = Some(i);
                    } else if releasing && had.is_some() {
                        s.held_by = None;
                    }
                    if b.target.is_ring_pad() && pressed(ev) {
                        if let Some(p) = self.pads.get_mut(&ev.device) {
                            p.used |= p.held;
                        }
                    }
                }
            }
            if last {
                self.states.entry(key.clone()).or_default().last_hw = Some(ev.value);
            }
        }
        // Nothing active took it: still track where the control is.
        self.states.entry(key).or_default().last_hw = Some(ev.value);
        out
    }

    /// Pads mode of `device`: on while latched or held; always on for a
    /// device with no pads mode key (its ring pads always play).
    pub fn ring_on(&self, bindings: &[Binding], device: &str) -> bool {
        let has_key = bindings
            .iter()
            .any(|b| b.device == device && b.target == InputTarget::PadsMode);
        !has_key || self.pads.get(device).is_some_and(|p| p.on())
    }

    /// The hand left a touch-sensitive fader: executors with an On release
    /// setting go there (the motor follows by feedback).
    fn let_go(
        &mut self,
        show: &Show,
        bindings: &[Binding],
        st: &mut EngineState,
        fader: &(String, Control),
        double_tap: bool,
        now: f64,
    ) {
        for b in bindings
            .iter()
            .filter(|b| b.device == fader.0 && b.control == fader.1)
        {
            if let InputTarget::ExecutorFader { slot, page } = &b.target {
                if let Some(id) = exec_for(show, st, *slot, *page) {
                    let _ = st.release_fader(show, id, double_tap, now);
                }
            }
        }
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
        let known = profile_for(&ev.device).and_then(|p| p.encoder_mode(&ev.control));
        let (detected, mode) = match known {
            Some(m) => ("encoder", m),
            None => detect(&ev.control, &self.learn_values),
        };
        let settled = known.is_some() || settled(&ev.control, mode, &self.learn_values);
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
            settled,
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
        self.clock += dt as f64;
        let blink_on = ((self.clock * BLINK_HZ * 2.0) as u64).is_multiple_of(2);
        self.charge = if self.encoders.on() {
            (self.charge + dt / CHARGE_SECONDS).min(1.0)
        } else {
            0.0
        };
        if self.grab_left > 0.0 {
            self.grab_left -= dt;
            if self.grab_left <= 0.0 {
                self.grab = None;
            }
        }
        if self.edit_left > 0.0 {
            self.edit_left -= dt;
            if self.edit_left <= 0.0 {
                self.end_edit();
            }
        }
        for (d, c) in std::mem::take(&mut self.edit_off) {
            if outputs(&d) {
                if let Some(m) = edit_message(&d, &c, None, Light::Off) {
                    fb.push(Feedback { device: d, midi: m });
                }
            }
        }
        for e in &self.edit {
            if !outputs(&e.device) {
                continue;
            }
            let light = if e.selected {
                Light::Blink
            } else if e.color.is_some() {
                Light::Dim
            } else {
                Light::Off
            };
            let Some(m) = edit_message(
                &e.device,
                &e.control,
                e.color,
                if e.selected && !blink_on {
                    Light::Off
                } else {
                    light
                },
            ) else {
                continue;
            };
            let key = (e.device.clone(), e.control.clone());
            if self.edit_sent.get(&key) != Some(&m) {
                self.edit_sent.insert(key, m.clone());
                fb.push(Feedback {
                    device: e.device.clone(),
                    midi: m,
                });
            }
        }
        let editing = self.editing();
        for b in bindings {
            if editing {
                continue;
            }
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
            let ring_on = !show.input.rings_off && self.ring_on(bindings, &b.device);
            if !active(bindings, b, ring_on) {
                continue;
            }
            let touched = self.touched.contains(&key);
            let s = self.states.entry(key).or_default();
            s.flash_left = (s.flash_left - dt).max(0.0);
            s.settle = (s.settle - dt).max(0.0);
            s.motor_left = (s.motor_left - dt).max(0.0);
            let ring = b.ring_out() != RingOut::None;
            // On the encoder bar (Moriz 16 Dec): the ring charges up when
            // Encoders mode turns on, then stays full; it blinks while its
            // attribute has a value in the programmer.
            let on_bar = match &b.alt {
                Some(InputTarget::Encoder { index }) if self.encoders.on() => Some(*index),
                _ => None,
            };
            // Switched off in Encoders mode: dark, the executor isn't played.
            let dead = self.encoders.on() && b.alt == Some(InputTarget::Nothing);
            let look = match &b.target {
                _ if dead => {
                    if !ring {
                        continue;
                    }
                    Some(Look::Ring(RingLook::Off))
                }
                _ if on_bar.is_some() => {
                    if !ring {
                        continue;
                    }
                    let index = on_bar.unwrap_or_default();
                    Some(Look::Ring(if self.charge < 1.0 {
                        RingLook::Fill(self.charge)
                    } else if self.encoders_marked.contains(&index) && !blink_on {
                        RingLook::Off
                    } else {
                        RingLook::Fill(1.0)
                    }))
                }
                InputTarget::EncodersMode => Some(Look::on_off(self.encoders.on(), Light::Dim)),
                t if ring => ring_target_look(show, st, &b.device, t, s).map(Look::Ring),
                InputTarget::PadsMode => Some(Look::on_off(ring_on, Light::Dim)),
                InputTarget::RingPad { index } => {
                    let pad = show.input.ring(&b.device).pad(*index, show.input.grid());
                    Some(match pad {
                        Some((slot, key)) => exec_key_look(show, st, slot, None, key),
                        None => Look::light(Light::Off),
                    })
                }
                InputTarget::RingFader { index } => Some(Look::Level(
                    show.input
                        .ring(&b.device)
                        .fader_slot(*index)
                        .and_then(|slot| exec_for(show, st, slot, None))
                        .map(|id| fader_level(show, st, id))
                        .unwrap_or(0.0),
                )),
                t => target_look(show, st, t, b.mode, s, &self.key_lights),
            };
            let Some(look) = look else {
                continue;
            };
            let mut own = false;
            let mut look = look;
            if let (Look::Level(l), InputMode::Auto) = (look, b.mode) {
                own = s.echo.is_some_and(|v| (v - l).abs() < 0.001);
                // A motor fader a hand is on only gets the hand's own
                // position: any other would push against the finger.
                if touched {
                    let Some(hw) = s.last_hw.filter(|_| own) else {
                        continue;
                    };
                    let Some(msg) = feedback_message(b, Look::Level(hw), blink_on) else {
                        continue;
                    };
                    if s.fb.as_ref() != Some(&msg) {
                        s.fb = Some(msg.clone());
                        fb.push(Feedback {
                            device: b.device.clone(),
                            midi: msg,
                        });
                    }
                    continue;
                }
                if s.echo.is_some() {
                    // It is no longer where it was last sent.
                    s.fb = None;
                }
                if own && s.settle > 0.0 {
                    continue;
                }
                s.echo = None;
                // Where the hardware shows the value: the executor's travel,
                // then the learned range. Its own value on a fader that
                // can't say when it is let go goes back where the hand
                // left it (the motor must not pull at a resting hand).
                let pos = match (own, s.last_hw) {
                    (true, Some(hw)) if !self.touch_seen.contains(&b.device) => hw,
                    _ => hw_pos(show, st, b, l),
                };
                look = Look::Level(pos);
            }
            let Some(msg) = feedback_message(b, look, blink_on) else {
                continue;
            };
            if s.fb.as_ref() != Some(&msg) {
                s.fb = Some(msg.clone());
                let moves = !own
                    || s.last_hw
                        .zip(level_of(&look))
                        .is_some_and(|(h, p)| (h - p).abs() > 0.01);
                if moves && matches!(b.control, Control::PitchBend { .. }) {
                    s.motor_left = MOTOR_TRAVEL;
                }
                fb.push(Feedback {
                    device: b.device.clone(),
                    midi: msg,
                });
            }
        }
        // Device displays (F1 7-segment): the current executor page.
        let mut devices: Vec<&str> = bindings.iter().map(|b| b.device.as_str()).collect();
        devices.sort_unstable();
        devices.dedup();
        for d in devices {
            let Some(p) = profile_for(d) else { continue };
            if !outputs(d) {
                continue;
            }
            // Ring on: its first button without the hundreds (11 = 111).
            let text = if bindings
                .iter()
                .any(|b| b.device == d && b.target.is_ring_pad())
                && !show.input.rings_off
                && self.ring_on(bindings, d)
            {
                page_text(show.input.ring(d).origin % 100, p.display_chars())
            } else {
                page_text(st.page, p.display_chars())
            };
            let Some(msg) = p.display_message(&text) else {
                continue;
            };
            if self.displays.get(d) != Some(&msg) {
                self.displays.insert(d.to_string(), msg.clone());
                fb.push(Feedback {
                    device: d.to_string(),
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

/// Whether `detect` has seen enough to be sure of `mode`: three messages
/// of a CC, and for an endless encoder a turn each way (1, 1, 1 is +1 in
/// two formats; only the other direction tells them apart).
fn settled(c: &Control, mode: InputMode, values: &[i32]) -> bool {
    if !matches!(c, Control::Cc { .. }) {
        return true;
    }
    values.len() >= 3
        && (mode == InputMode::Auto
            || (values.iter().any(|&v| v < 64) && values.iter().any(|&v| v > 64)))
}

/// Whether a binding acts now. Ring pads play while pads mode is on;
/// other bindings on a control that also has a ring pad binding act
/// while it is off; everything else always.
fn active(bindings: &[Binding], b: &Binding, ring_on: bool) -> bool {
    if b.target.is_ring_pad() {
        return ring_on;
    }
    let layered = bindings
        .iter()
        .any(|x| x.device == b.device && x.control == b.control && x.target.is_ring_pad());
    !layered || !ring_on
}

/// The step an endless encoder sent (relative modes), as a level change;
/// None for absolute controls.
fn relative_step(b: &Binding, ev: &InputEvent) -> Option<f32> {
    let v = ev.raw & 0x7f;
    Some(match b.mode {
        InputMode::RelativeTwos => (if v >= 64 { v - 128 } else { v }) as f32 * ENCODER_TICK,
        InputMode::RelativeSigned => {
            let n = (v & 0x3f) as f32;
            (if v & 0x40 != 0 { -n } else { n }) * ENCODER_TICK
        }
        InputMode::RelativeOffset => (v - 64) as f32 * ENCODER_TICK,
        _ => return None,
    })
}

/// Press (true) or release (false), or None if the key did not change.
fn edge(ev: &InputEvent, last: Option<f32>) -> Option<bool> {
    let down = pressed(ev);
    let was = last.is_some_and(|v| {
        pressed(&InputEvent {
            value: v,
            ..ev.clone()
        })
    });
    (down != was).then_some(down)
}

/// The executor's hardware fader travel (full when it has none).
fn travel_of(show: &Show, id: ExecutorId) -> crate::model::Travel {
    show.executor(id).map(|e| e.travel).unwrap_or_default()
}

/// The hardware position (0..1 as the control sends it) that shows level
/// `l` of a binding's target: the executor's travel, then the learned range.
fn hw_pos(show: &Show, st: &EngineState, b: &Binding, l: f32) -> f32 {
    let id = match &b.target {
        InputTarget::ExecutorFader { .. } | InputTarget::RingFader { .. } => {
            exec_of(show, st, &b.device, &b.target)
        }
        _ => None,
    };
    let p = id.map_or(l, |id| travel_of(show, id).pos(l));
    match b.range {
        Some([lo, hi]) if hi > lo => lo + p * (hi - lo),
        _ => p,
    }
}

fn level_of(look: &Look) -> Option<f32> {
    match look {
        Look::Level(l) => Some(*l),
        _ => None,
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

/// The executor a binding works on now (page and ring followed).
fn exec_of(show: &Show, st: &EngineState, device: &str, t: &InputTarget) -> Option<ExecutorId> {
    match t {
        InputTarget::ExecutorFader { slot, page }
        | InputTarget::ExecutorKnob { slot, page, .. }
        | InputTarget::ExecutorKey { slot, page, .. } => exec_for(show, st, *slot, *page),
        InputTarget::RingFader { index } => show
            .input
            .ring(device)
            .fader_slot(*index)
            .and_then(|slot| exec_for(show, st, slot, None)),
        InputTarget::RingPad { index } => show
            .input
            .ring(device)
            .pad(*index, show.input.grid())
            .and_then(|(slot, _)| exec_for(show, st, slot, None)),
        _ => None,
    }
}

/// A control of the executor whose pop-up is open: a turn moves the list
/// cursor (encoder 9), a key press picks (Cursor tap). Nothing reaches the
/// executor meanwhile.
fn drive_popup(b: &Binding, s: &mut BindState, ev: &InputEvent) -> Option<ScreenEvent> {
    let key = matches!(
        b.target,
        InputTarget::ExecutorKey { .. } | InputTarget::RingPad { .. }
    );
    if key {
        let down = edge(ev, s.last_hw)?;
        // The press that opened the list may still be held: its release
        // must not count, and must not reach the executor later.
        s.named = false;
        s.held = None;
        return down.then(|| ScreenEvent::Key {
            key: "Cursor tap".into(),
            pressed: true,
        });
    }
    let delta = match relative_step(b, ev) {
        Some(d) => d,
        None => ev.value - s.last_hw?,
    };
    (delta != 0.0).then_some(ScreenEvent::Encoder { index: 9, delta })
}

/// Drives one binding's target from a hardware value.
fn drive(
    show: &Show,
    st: &mut EngineState,
    b: &Binding,
    s: &mut BindState,
    ev: &InputEvent,
    now: f64,
    typing: bool,
) -> Option<ScreenEvent> {
    let level = ev.value.clamp(0.0, 1.0);
    match &b.target {
        InputTarget::RingFader { index } => {
            let slot = show.input.ring(&b.device).fader_slot(*index)?;
            let id = exec_for(show, st, slot, None)?;
            let console = fader_level(show, st, id);
            let level = travel_of(show, id).value(level);
            if pick_up(b, s, Some(id), console, level) {
                let _ = st.set_fader(show, id, level, now);
                s.sent = Some((Some(id), fader_level(show, st, id)));
                s.echo = s.sent.map(|x| x.1);
            }
            None
        }
        InputTarget::ExecutorFader { slot, page } => {
            let id = exec_for(show, st, *slot, *page)?;
            let console = fader_level(show, st, id);
            // An endless encoder turns the level from where it is, or
            // fires the executor's turn functions (Turns), one per message.
            if let Some(d) = relative_step(b, ev) {
                if d != 0.0
                    && st
                        .executor_turn(show, id, if d > 0.0 { 1 } else { -1 }, now)
                        .unwrap_or(false)
                {
                    s.flash_right = d > 0.0;
                    s.flash_left = RING_FLASH;
                    return None;
                }
                let _ = st.set_fader(show, id, console + d, now);
                s.sent = Some((Some(id), fader_level(show, st, id)));
                s.echo = s.sent.map(|x| x.1);
            } else if let Some(level) = Some(travel_of(show, id).value(level))
                .filter(|&l| pick_up(b, s, Some(id), console, l))
            {
                // Moved while its key is held: the key's tap is used up.
                if let Some(t) = st.held_turn.get_mut(&id) {
                    *t = true;
                }
                let _ = st.set_fader(show, id, level, now);
                s.sent = Some((Some(id), fader_level(show, st, id)));
                s.echo = s.sent.map(|x| x.1);
            }
            None
        }
        InputTarget::ExecutorKnob { slot, func, page } => {
            let id = exec_for(show, st, *slot, *page)?;
            let seq = match show.executor(id)?.assignment {
                crate::Assignment::Sequence(q) => q,
                _ => return None,
            };
            let console = st.knob(*func, seq);
            if let Some(d) = relative_step(b, ev) {
                st.set_knob(show, *func, seq, console + d, now);
            } else if pick_up(b, s, Some(id), console, level) {
                st.set_knob(show, *func, seq, level, now);
            }
            s.sent = Some((Some(id), st.knob(*func, seq)));
            s.echo = s.sent.map(|x| x.1);
            None
        }
        InputTarget::GrandMaster => {
            if pick_up(b, s, None, st.grand_master, level) {
                st.set_grand_master(level);
                s.sent = Some((None, st.grand_master));
                s.echo = s.sent.map(|x| x.1);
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
            let ring_pad = match key_target {
                InputTarget::RingPad { index } => {
                    show.input.ring(&b.device).pad(*index, show.input.grid())
                }
                _ => None,
            };
            // A command is typed: the executor completes it (Store, Move,
            // Label …), as a tap on screen does; its release does nothing.
            let exec_slot = match key_target {
                InputTarget::ExecutorKey { slot, page, .. } => Some((*slot, *page)),
                InputTarget::RingPad { .. } => ring_pad.map(|(slot, _)| (slot, None)),
                _ => None,
            };
            if let Some((slot, page)) = exec_slot {
                if down && typing {
                    s.named = true;
                    let shown = exec_for(show, st, slot, page)
                        .and_then(|id| show.executor(id))
                        .map(|e| e.page)
                        .unwrap_or(page.unwrap_or(st.page));
                    return Some(ScreenEvent::Object {
                        text: format!("Executor {shown}.{slot}"),
                    });
                }
                // MA3 Select key function: the screen selects the executor.
                if down {
                    let key = match key_target {
                        InputTarget::ExecutorKey { key, .. } => Some(*key),
                        _ => ring_pad.map(|(_, key)| key),
                    };
                    let id = exec_for(show, st, slot, page);
                    let func = id
                        .and_then(|id| show.executor(id))
                        .zip(key)
                        .and_then(|(e, k)| e.keys.get(k).copied());
                    use crate::model::KeyFunction as K;
                    match (id, func) {
                        (Some(id), Some(K::Select)) => {
                            s.named = true;
                            return Some(ScreenEvent::Select { executor: id });
                        }
                        (Some(id), Some(f @ (K::Load | K::Goto))) => {
                            s.named = true;
                            return Some(ScreenEvent::CueList {
                                executor: id,
                                goto: f == K::Goto,
                            });
                        }
                        _ => {}
                    }
                }
                if !down && std::mem::take(&mut s.named) {
                    return None;
                }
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
                InputTarget::RingPad { .. } => {
                    let (id, key) = if down {
                        let (slot, key) = ring_pad?;
                        let id = exec_for(show, st, slot, None)?;
                        s.held = Some(id);
                        s.held_key = key;
                        (id, key)
                    } else {
                        (s.held.take()?, s.held_key)
                    };
                    let _ = st.executor_key(show, id, key, down, now);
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
/// How a key or pad is lit. Devices show these as their profile says
/// (brightness, colour codes); without a profile, Dim shows as off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Light {
    /// Nothing there (no executor, nothing to do).
    #[default]
    Off,
    /// There, not active: a mapped key, an executor with a sequence.
    Dim,
    /// Active: running executor, mode on, something to clear.
    On,
    /// Waiting for you: a typed command to run.
    Blink,
}

/// What a bound control should show: the console state, not device
/// bytes. A profile turns it into the device's messages, so new targets
/// (executor colours, a page display) only say what to show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Look {
    /// Fader position or LED ring, 0..1.
    Level(f32),
    /// A key or pad light, optionally in a colour (RGB pads).
    Light {
        light: Light,
        color: Option<[u8; 3]>,
    },
    /// An encoder's LED ring.
    Ring(RingLook),
}

/// What an encoder's LED ring shows, from what the encoder does on its
/// executor (Moriz 16 Dec; canvas S9eqbkrJsCs8xpi5dawQdD).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RingLook {
    /// Nothing to turn: dark.
    Off,
    /// A level, filled from the left (Master, Temp, X-Fade, masters).
    Fill(f32),
    /// 0.5 = normal, lit from the centre (Speed, Rate, speed masters).
    Centre(f32),
    /// One dot: where you are (the current cue when turning steps cues).
    Dot(f32),
    /// A turn fired a key function: that half lights (right = true).
    Side(bool),
}

/// How long the rings take to charge up when Encoders mode turns on.
const CHARGE_SECONDS: f32 = 0.5;

/// How long a step's side flash lasts, seconds.
const RING_FLASH: f32 = 0.15;

/// A control that reported nothing for this long rests, seconds.
const SETTLE: f32 = 0.2;

/// A motor fader let go in mid-move may drive back this long, seconds: until
/// the position it was let go at has reached it.
const RELEASE_PULL: f32 = 0.15;

/// A motor fader is where it was sent after this long, seconds.
const MOTOR_TRAVEL: f32 = 1.0;

/// The ring look of an encoder/knob binding, from its executor function.
fn ring_target_look(
    show: &Show,
    st: &EngineState,
    device: &str,
    t: &InputTarget,
    s: &BindState,
) -> Option<RingLook> {
    use crate::Assignment as A;
    let exec = match t {
        InputTarget::ExecutorFader { slot, page } => exec_for(show, st, *slot, *page),
        InputTarget::RingFader { index } => show
            .input
            .ring(device)
            .fader_slot(*index)
            .and_then(|slot| exec_for(show, st, slot, None)),
        InputTarget::ExecutorKnob { slot, func, page } => {
            return Some(
                match exec_for(show, st, *slot, *page)
                    .and_then(|id| show.executor(id))
                    .map(|e| &e.assignment)
                {
                    Some(A::Sequence(q)) => RingLook::Centre(st.knob(*func, *q)),
                    _ => RingLook::Off,
                },
            );
        }
        InputTarget::GrandMaster => return Some(RingLook::Fill(st.grand_master)),
        _ => return None,
    };
    let Some(e) = exec.and_then(|id| show.executor(id)) else {
        return Some(RingLook::Off);
    };
    if s.flash_left > 0.0 {
        return Some(RingLook::Side(s.flash_right));
    }
    // The key held with a hold + turn layer: that layer's look.
    let action = match (st.held_turn.contains_key(&e.id), e.turns.hold) {
        (true, Some(h)) => h,
        _ => e.turns.turn,
    };
    let level = fader_level(show, st, e.id);
    Some(match (action, &e.assignment) {
        (_, A::Empty) => RingLook::Off,
        (crate::TurnAction::Keys { .. }, A::Sequence(q)) => {
            let n = show.sequence(*q).map_or(0, |q| q.cues.len());
            match st.playbacks.get(q) {
                Some(p) if n > 1 => RingLook::Dot(p.cue as f32 / (n - 1) as f32),
                Some(_) => RingLook::Dot(0.0),
                None => RingLook::Off,
            }
        }
        (crate::TurnAction::Keys { .. }, _) => RingLook::Off,
        (_, A::Sequence(_)) => match e.fader {
            crate::FaderFunction::Speed | crate::FaderFunction::Rate => RingLook::Centre(level),
            _ => RingLook::Fill(level),
        },
        (_, A::SpeedMaster(_) | A::FxSpeed | A::RateMaster) => RingLook::Centre(level),
        (_, A::GroupMaster(_) | A::GrandMaster) => RingLook::Fill(level),
    })
}

/// A ring look as the device's messages.
fn ring_message(b: &Binding, r: RingLook) -> Option<Vec<u8>> {
    let Control::Cc { channel, number } = b.control else {
        return None;
    };
    let pos = |v: f32| (v.clamp(0.0, 1.0) * 10.0).round() as u8 + 1;
    Some(match b.ring_out() {
        RingOut::None => return None,
        RingOut::Value => {
            let v = match r {
                RingLook::Off | RingLook::Side(false) => 0.0,
                RingLook::Side(true) => 1.0,
                RingLook::Fill(v) | RingLook::Centre(v) | RingLook::Dot(v) => v.clamp(0.0, 1.0),
            };
            vec![0xb0 | (channel - 1), number, (v * 127.0).round() as u8]
        }
        // Mackie V-Pot ring byte: mode in bits 4-5 (0 dot, 1 from the
        // centre, 2 fill from the left), position 1-11 in bits 0-3, 0 dark.
        RingOut::Mackie => {
            let byte = match r {
                RingLook::Off => 0,
                RingLook::Fill(v) => 0x20 | (v.clamp(0.0, 1.0) * 11.0).round() as u8,
                RingLook::Centre(v) => 0x10 | pos(v),
                RingLook::Dot(v) => pos(v),
                RingLook::Side(right) => 0x10 | if right { 11 } else { 1 },
            };
            vec![0xb0 | (channel - 1), number.wrapping_add(32) & 0x7f, byte]
        }
    })
}

impl Look {
    fn light(light: Light) -> Look {
        Look::Light { light, color: None }
    }
    fn on_off(on: bool, otherwise: Light) -> Look {
        Look::light(if on { Light::On } else { otherwise })
    }
}

/// The page number for a display `chars` wide, right-aligned. Too long:
/// its last digits.
fn page_text(page: u16, chars: usize) -> String {
    let t = page.to_string();
    if t.len() > chars {
        t[t.len() - chars..].to_string()
    } else {
        format!("{t:>chars$}")
    }
}

/// System exclusive message Pult's HID bridges understand: show `text` on
/// the device's display. 0x7D is the MIDI non-commercial manufacturer id;
/// these never go to a real MIDI port.
pub const BRIDGE_DISPLAY: [u8; 4] = [0xf0, 0x7d, b'P', b'D'];

/// Blinking keys change twice a second, all devices in step.
const BLINK_HZ: f64 = 2.0;

fn target_look(
    show: &Show,
    st: &EngineState,
    t: &InputTarget,
    mode: InputMode,
    s: &BindState,
    keys: &BTreeMap<String, Light>,
) -> Option<Look> {
    Some(match t {
        InputTarget::ExecutorFader { slot, page } => match exec_for(show, st, *slot, *page) {
            Some(id) => Look::Level(fader_level(show, st, id)),
            None => Look::light(Light::Off),
        },
        InputTarget::GrandMaster => Look::Level(st.grand_master),
        InputTarget::ExecutorKnob { slot, func, page } => Look::Level(
            exec_for(show, st, *slot, *page)
                .and_then(|id| match show.executor(id)?.assignment {
                    crate::Assignment::Sequence(q) => Some(st.knob(*func, q)),
                    _ => None,
                })
                .unwrap_or(0.5),
        ),
        InputTarget::ExecutorKey { slot, page, key } => exec_key_look(show, st, *slot, *page, *key),
        InputTarget::Blackout => Look::on_off(st.blackout, Light::Dim),
        InputTarget::Page { page } => Look::light(page_light(show, st, *page)),
        InputTarget::PageNext => Look::light(page_step_light(show, st, true)),
        InputTarget::PagePrev => Look::light(page_step_light(show, st, false)),
        InputTarget::Key { .. } if mode == InputMode::Toggle => Look::on_off(s.toggled, Light::Dim),
        // As the screen with controller input on says (see `key_lights`);
        // dim until a screen has said anything.
        InputTarget::Key { key } => Look::light(keys.get(key).copied().unwrap_or(Light::Dim)),
        InputTarget::Encoder { .. } | InputTarget::Nothing => return None,
        InputTarget::PadsMode | InputTarget::EncodersMode | InputTarget::RingMove { .. } => {
            Look::light(Light::Dim)
        }
        // Worked out in `tick` (needs the device's ring).
        InputTarget::RingPad { .. } | InputTarget::RingFader { .. } => return None,
    })
}

/// Whether any page `pages` picks has executors. Fixed executors belong
/// to every page, so they don't count.
fn pages_used(show: &Show, pages: impl Fn(u16) -> bool) -> bool {
    show.executors
        .iter()
        .any(|e| pages(e.page) && !e.fixed && e.assignment != crate::Assignment::Empty)
}

/// A Page n key: on = the current page, dim = executors on it (dark on
/// LEDs that can't dim), dark = empty.
fn page_light(show: &Show, st: &EngineState, page: u16) -> Light {
    if st.page == page {
        Light::On
    } else if pages_used(show, |p| p == page) {
        Light::Dim
    } else {
        Light::Off
    }
}

/// Page + / Page - keys: on when a page that way has executors, else dim
/// (dark on LEDs that can't dim, like the X-Touch).
fn page_step_light(show: &Show, st: &EngineState, next: bool) -> Light {
    let cur = st.page;
    if pages_used(show, |p| if next { p > cur } else { p < cur }) {
        Light::On
    } else {
        Light::Dim
    }
}

/// MA3: dark with nothing on it, dim with a sequence, on running. A key
/// with no function (Empty) stays dark.
fn exec_key_look(show: &Show, st: &EngineState, slot: u16, page: Option<u16>, key: usize) -> Look {
    let id = exec_for(show, st, slot, page);
    let empty = id.and_then(|id| show.executor(id)).is_some_and(|e| {
        matches!(
            e.keys.get(key),
            None | Some(crate::model::KeyFunction::Empty)
        )
    });
    if empty {
        return Look::light(Light::Off);
    }
    let seq = id.and_then(|id| EngineState::executor_sequence(show, id).ok());
    match seq {
        None => Look::light(Light::Off),
        Some(seq) => Look::on_off(
            st.playbacks.get(&seq).is_some_and(|p| p.release.is_none()),
            Light::Dim,
        ),
    }
}

/// The message that shows `look` on a control, from its profile.
/// `blink_on`: the blink clock's phase.
fn feedback_message(b: &Binding, look: Look, blink_on: bool) -> Option<Vec<u8>> {
    if let Look::Ring(r) = look {
        return ring_message(b, r);
    }
    // In a controller layout section: four levels in its colour. Faint =
    // belongs to the section (nothing there), mid = assigned, full = playing.
    if let (Some([r, g, bl]), Look::Light { light, .. }) = (b.color, &look) {
        let lit = match light {
            Light::Blink if !blink_on => Light::Off,
            Light::Blink => Light::On,
            l => *l,
        };
        let f = match lit {
            Light::Off => 0.12,
            Light::Dim => 0.4,
            _ => 1.0,
        };
        let sc = |v: u8| (v as f32 * f).round().max(if v > 0 { 1.0 } else { 0.0 }) as u8;
        if let Some(m) =
            profile_for(&b.device).and_then(|p| p.color_message(&b.control, [sc(r), sc(g), sc(bl)]))
        {
            return Some(m);
        }
        if let (
            Some(FeedbackStyle::Led {
                on,
                dim,
                off,
                channel,
            }),
            Control::Note {
                channel: ch,
                number,
            },
        ) = (
            profile_for(&b.device).and_then(|p| p.feedback(&b.control)),
            &b.control,
        ) {
            // Brightness LEDs (F1 buttons): the same four levels in brightness.
            // LEDs that can't dim (X-Touch: dim = off) are only on or off, below.
            if on >= 64 && dim != off {
                let vel = match lit {
                    Light::Off => (on / 20).max(off + 1),
                    Light::Dim => on / 4,
                    _ => on,
                };
                return Some(vec![0x90 | (channel.unwrap_or(*ch) - 1), *number, vel]);
            }
        }
    }
    let style = profile_for(&b.device)
        .and_then(|p| p.feedback(&b.control))
        .unwrap_or(FeedbackStyle::Echo);
    let led = |light: Light, on: u8, dim: u8, off: u8| match light {
        Light::Off => off,
        Light::Dim => dim,
        Light::On => on,
        Light::Blink if blink_on => on,
        Light::Blink => off,
    };
    // A level on a light (fader target on a key) lights from half up; a
    // light on a level control (LED ring) is full or empty.
    let as_light = |l: f32| if l >= 0.5 { Light::On } else { Light::Off };
    let level = match look {
        Look::Level(l) => l.clamp(0.0, 1.0),
        Look::Ring(_) => return None,
        Look::Light { light, .. } => {
            if led(light, 1, 0, 0) == 1 {
                1.0
            } else {
                0.0
            }
        }
    };
    Some(match (&b.control, style) {
        (Control::Cc { channel, number }, _) => {
            vec![0xb0 | (channel - 1), *number, (level * 127.0).round() as u8]
        }
        (Control::PitchBend { channel }, _) => {
            let v = (level * 16383.0).round() as u16;
            vec![0xe0 | (channel - 1), (v & 0x7f) as u8, (v >> 7) as u8]
        }
        (Control::Note { channel, number }, style) => {
            let light = match look {
                Look::Level(l) => as_light(l),
                Look::Light { light, .. } => light,
                Look::Ring(_) => return None,
            };
            let (ch, vel) = match style {
                FeedbackStyle::Led {
                    on,
                    dim,
                    off,
                    channel: c,
                } => (c.unwrap_or(*channel), led(light, on, dim, off)),
                _ => (*channel, led(light, 127, 0, 0)),
            };
            vec![0x90 | (ch - 1), *number, vel]
        }
        _ => return None,
    })
}

/// Pult's own message to its HID bridge: pad colour (pad, r, g, b 0-127).
pub const BRIDGE_COLOR: [u8; 4] = [0xf0, 0x7d, b'P', b'C'];

/// A light for Menu > Controllers: the colour on RGB pads (full when On,
/// a third when Dim), else the device's own LED levels. Motor faders and
/// LED rings (echo controls) are left alone.
fn edit_message(
    device: &str,
    c: &Control,
    color: Option<[u8; 3]>,
    light: Light,
) -> Option<Vec<u8>> {
    let p = profile_for(device)?;
    let rgb = match light {
        Light::Off => [0, 0, 0],
        Light::Dim => color
            .map(|[r, g, b]| [r / 3, g / 3, b / 3])
            .unwrap_or([60, 60, 60]),
        Light::On | Light::Blink => color.unwrap_or([255, 255, 255]),
    };
    if let Some(m) = p.color_message(c, rgb) {
        return Some(m);
    }
    match p.feedback(c)? {
        FeedbackStyle::Echo => None,
        FeedbackStyle::Led { .. } => {
            let b = Binding {
                touch: None,
                device: device.to_string(),
                control: c.clone(),
                target: InputTarget::Blackout,
                mode: InputMode::Auto,
                feedback: None,
                name: None,
                surface: None,
                color: None,
                range: None,
                ring: None,
                alt: None,
            };
            feedback_message(&b, Look::light(light), true)
        }
    }
}

// ---- device profiles ----------------------------------------------------

/// How a profile lights a control.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FeedbackStyle {
    /// Send the value back on the same message (motor fader, CC LED ring).
    Echo,
    /// Note LED: velocity for on, dim and off, optionally on another
    /// channel (APC mini mk2 sets brightness by channel). Blink is done
    /// by switching between on and off.
    Led {
        on: u8,
        dim: u8,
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
        adds: "Motor faders, key LEDs, encoder rings",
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
    /// The layout Pult sets up when this device first appears in a show
    /// that has no bindings for it. Empty for profiles without one.
    pub fn default_bindings(&self, device: &str) -> Vec<Binding> {
        let b = |control: Control, target: InputTarget, mode: InputMode| Binding {
            touch: None,
            device: device.to_string(),
            name: self.name(&control),
            control,
            target,
            mode,
            feedback: None,
            surface: None,
            color: None,
            range: None,
            ring: None,
            alt: None,
        };
        let note = |number| Control::Note { channel: 1, number };
        let key = |k: &str| InputTarget::Key { key: k.into() };
        let mut out = Vec::new();
        if self.id == "kontrol-f1" {
            // Surface 1 in reading order (ui/src/lib/controllers.ts, F1
            // template): knobs with the pad under them 101-104, the other
            // pads 105-116, faders with the Stop button under them
            // 117-120. Every control group is one executor (14 Dec).
            for col in 0..4u8 {
                let c = col as u16;
                out.push(b(
                    Control::PitchBend { channel: col + 1 },
                    InputTarget::ExecutorFader {
                        slot: 101 + c,
                        page: None,
                    },
                    InputMode::Auto,
                ));
                for row in 0..4u8 {
                    out.push(b(
                        note(row * 4 + col),
                        InputTarget::ExecutorKey {
                            slot: if row == 0 {
                                101 + c
                            } else {
                                105 + (row as u16 - 1) * 4 + c
                            },
                            key: 0,
                            page: None,
                        },
                        InputMode::Auto,
                    ));
                }
                out.push(b(
                    Control::PitchBend { channel: col + 5 },
                    InputTarget::ExecutorFader {
                        slot: 117 + c,
                        page: None,
                    },
                    InputMode::Auto,
                ));
                out.push(b(
                    note(29 + col),
                    InputTarget::ExecutorKey {
                        slot: 117 + c,
                        key: 0,
                        page: None,
                    },
                    InputMode::Auto,
                ));
            }
            // Pads mode (Shift: tap latches, hold is momentary): all 16
            // pads play the ring of button executors instead.
            for n in 0..16u8 {
                out.push(b(
                    note(n),
                    InputTarget::RingPad { index: n as u16 },
                    InputMode::Auto,
                ));
            }
            out.push(b(note(19), InputTarget::PadsMode, InputMode::Auto));
            out.push(b(
                Control::Cc {
                    channel: 1,
                    number: 1,
                },
                // Browse turns the focused value (the value tapped last).
                InputTarget::Encoder { index: 0 },
                InputMode::RelativeTwos,
            ));
            for (n, k) in [
                (23, "Clear"),
                // Browse push: calculator for the focused value, its Please
                // while open, Please for a typed command line.
                (24, "Calc"),
                (22, "Store"),
                (21, "Update"),
                // Top row, left to right.
                (16, "Label"),
                (17, "Move"),
                (18, "Delete"),
            ] {
                out.push(b(note(n), key(k), InputMode::Auto));
            }
        }
        out
    }

    /// Default ring bindings (ring pads, pads mode key) a show made
    /// before rings is missing for `device`: added when the device comes
    /// online, as long as it has no ring bindings and the controls they
    /// need for pads mode are free.
    pub fn missing_ring_bindings(&self, device: &str, have: &[Binding]) -> Vec<Binding> {
        let mine: Vec<&Binding> = have.iter().filter(|b| b.device == device).collect();
        if mine.is_empty()
            || mine
                .iter()
                .any(|b| b.target.is_ring_pad() || b.target == InputTarget::PadsMode)
        {
            return vec![];
        }
        let defaults: Vec<Binding> = self
            .default_bindings(device)
            .into_iter()
            .filter(|b| b.target.is_ring_pad() || b.target == InputTarget::PadsMode)
            .collect();
        let key_free = defaults
            .iter()
            .filter(|d| d.target == InputTarget::PadsMode)
            .all(|d| !mine.iter().any(|b| b.control == d.control));
        if key_free {
            defaults
        } else {
            vec![]
        }
    }

    /// Shows from before ring faders: the device's faders still bound to
    /// executors 1, 2 … as in the old default layout move to the ring's
    /// faders. Returns how many changed.
    pub fn upgrade_ring_faders(&self, device: &str, have: &mut [Binding]) -> usize {
        let defaults = self.default_bindings(device);
        let mut n = 0;
        for d in defaults.iter() {
            let InputTarget::RingFader { index } = d.target else {
                continue;
            };
            for b in have
                .iter_mut()
                .filter(|b| b.device == device && b.control == d.control)
            {
                if b.target
                    == (InputTarget::ExecutorFader {
                        slot: index + 1,
                        page: None,
                    })
                {
                    b.target = d.target.clone();
                    n += 1;
                }
            }
        }
        n
    }

    /// Characters the device's display shows (0: no display).
    pub fn display_chars(&self) -> usize {
        match self.id {
            "kontrol-f1" => 2,
            _ => 0,
        }
    }

    /// The message that shows `text` on the device's display.
    pub fn display_message(&self, text: &str) -> Option<Vec<u8>> {
        match self.id {
            "kontrol-f1" => {
                let mut m = BRIDGE_DISPLAY.to_vec();
                m.extend(text.bytes().filter(|b| b.is_ascii() && *b >= 0x20).take(2));
                m.push(0xf7);
                Some(m)
            }
            _ => None,
        }
    }

    /// A message that lights an RGB pad in a colour (0-255 each), if the
    /// control can show colours.
    pub fn color_message(&self, c: &Control, [r, g, b]: [u8; 3]) -> Option<Vec<u8>> {
        match (self.id, c) {
            (
                "kontrol-f1",
                Control::Note {
                    channel: 1,
                    number: n @ 0..=15,
                },
            ) => {
                let mut m = BRIDGE_COLOR.to_vec();
                m.extend([*n, r / 2, g / 2, b / 2, 0xf7]);
                Some(m)
            }
            // APC mini mk2 RGB sysex (0x24): start pad, end pad, then R, G, B as MSB/LSB pairs.
            (
                "apc-mini-mk2",
                Control::Note {
                    channel: 1,
                    number: n @ 0..=63,
                },
            ) => {
                let mut m = vec![0xf0, 0x47, 0x7f, 0x4f, 0x24, 0x00, 0x08, *n, *n];
                for v in [r, g, b] {
                    m.extend([v >> 7, v & 0x7f]);
                }
                m.push(0xf7);
                Some(m)
            }
            _ => None,
        }
    }

    /// How a known endless encoder of the device counts.
    pub fn encoder_mode(&self, c: &Control) -> Option<InputMode> {
        match (self.id, c) {
            (
                "xtouch",
                Control::Cc {
                    channel: 1,
                    number: 16..=23,
                },
            ) => Some(InputMode::RelativeSigned),
            (
                "kontrol-f1",
                Control::Cc {
                    channel: 1,
                    number: 1,
                },
            ) => Some(InputMode::RelativeTwos),
            _ => None,
        }
    }

    /// The motor fader whose touch `c` reports (Mackie: notes 104-112).
    fn touched_fader(&self, c: &Control) -> Option<Control> {
        match (self.id, c) {
            (
                "xtouch",
                Control::Note {
                    channel: 1,
                    number: n @ 104..=112,
                },
            ) => Some(Control::PitchBend { channel: n - 103 }),
            _ => None,
        }
    }

    /// The LED ring a known encoder of the device has (Mackie V-Pots on
    /// the X-Touch in MC mode).
    pub fn ring_out(&self, c: &Control) -> Option<RingOut> {
        match (self.id, c) {
            (
                "xtouch",
                Control::Cc {
                    channel: 1,
                    number: 16..=23,
                },
            ) => Some(RingOut::Mackie),
            _ => None,
        }
    }

    /// Feedback the device has for a control, if any.
    pub fn feedback(&self, c: &Control) -> Option<FeedbackStyle> {
        match (self.id, c) {
            // Mackie Control: motor faders on pitch bend 1-9, LEDs on the
            // buttons' own notes (127 on, 0 off).
            ("xtouch", Control::PitchBend { channel: 1..=9 }) => Some(FeedbackStyle::Echo),
            ("xtouch", Control::Note { channel: 1, .. }) => Some(FeedbackStyle::Led {
                on: 127,
                dim: 0,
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
                // Palette 1: dark grey.
                dim: 1,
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
                dim: 0,
                off: 0,
                channel: None,
            }),
            // Kontrol F1 through pultd's HID bridge: pads amber when on,
            // dim white when dim, dark when off; button LEDs by brightness
            // (velocity).
            (
                "kontrol-f1",
                Control::Note {
                    channel: 1,
                    number: 0..=15,
                },
            ) => Some(FeedbackStyle::Led {
                on: 127,
                dim: 8,
                off: 0,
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
                dim: 12,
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
            touch: None,
            device: "nano".into(),
            control,
            target,
            mode: InputMode::Auto,
            feedback: None,
            name: None,
            surface: None,
            color: None,
            range: None,
            ring: None,
            alt: None,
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
    fn strip_knob_turns_sequence_rate_and_speed() {
        let show = sample_show();
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let (slot, id) = first_exec(&show);
        let seq = match show.executor(id).unwrap().assignment {
            crate::Assignment::Sequence(q) => q,
            _ => unreachable!(),
        };
        let mut rate = bind(
            Control::Cc {
                channel: 1,
                number: 16,
            },
            InputTarget::ExecutorKnob {
                slot,
                func: crate::KnobFunction::Rate,
                page: None,
            },
        );
        rate.mode = InputMode::RelativeTwos;
        let speed = bind(
            Control::Cc {
                channel: 1,
                number: 17,
            },
            InputTarget::ExecutorKnob {
                slot,
                func: crate::KnobFunction::Speed,
                page: None,
            },
        );
        let b = vec![rate, speed];
        let mut rt = InputRuntime::default();
        let normal = st.sequence_rate(&show, seq);
        // Endless encoder: +10 ticks from 50 %.
        rt.event(&show, &b, &mut st, &cc(16, 10), 0.0);
        assert!((st.knob(crate::KnobFunction::Rate, seq) - 0.6).abs() < 1e-4);
        assert!((st.sequence_rate(&show, seq) - normal * 1.2).abs() < 1e-3);
        // Absolute knob picks up at 50 %, then sets the speed.
        rt.event(&show, &b, &mut st, &cc(17, 60), 0.0);
        rt.event(&show, &b, &mut st, &cc(17, 127), 0.0);
        assert!((st.sequence_speed(&show, seq) - 2.0).abs() < 1e-3);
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
        let mut show = sample_show();
        for e in &mut show.executors {
            e.keys = vec![crate::KeyFunction::Go];
        }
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
    fn key_lights_reach_the_controller() {
        let show = sample_show();
        let st = EngineState {
            page: 1,
            ..Default::default()
        };
        let f1 = "Traktor Kontrol F1";
        let note = |n| Control::Note {
            channel: 1,
            number: n,
        };
        let b = vec![
            Binding {
                device: f1.into(),
                ..bind(
                    note(23),
                    InputTarget::Key {
                        key: "Clear".into(),
                    },
                )
            },
            Binding {
                device: f1.into(),
                ..bind(
                    note(22),
                    InputTarget::Key {
                        key: "Please".into(),
                    },
                )
            },
        ];
        let mut rt = InputRuntime::default();
        // Nothing said yet: mapped keys are dim (F1 button dim = 12).
        let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
        assert_eq!(fb[0].midi, vec![0x90, 23, 12]);
        rt.key_lights.insert("Clear".into(), Light::On);
        rt.key_lights.insert("Please".into(), Light::Blink);
        let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
        assert_eq!(fb[0].midi, vec![0x90, 23, 127]);
        assert_eq!(fb[1].midi, vec![0x90, 22, 127]);
        // Half a blink later only Please changes.
        let (_, fb) = rt.tick(&show, &b, &st, 0.25, &|_| true);
        assert_eq!(
            fb,
            vec![Feedback {
                device: f1.into(),
                midi: vec![0x90, 22, 0]
            }]
        );
    }

    #[test]
    fn surface_keys_on_an_x_touch_are_on_or_off() {
        // Its LEDs can't dim: any brightness in between would show as on.
        let show = sample_show();
        let st = EngineState {
            page: 1,
            ..Default::default()
        };
        let b = vec![Binding {
            device: "X-TOUCH COMPACT".into(),
            color: Some([155, 107, 214]),
            ..bind(
                Control::Note {
                    channel: 1,
                    number: 94,
                },
                InputTarget::Key {
                    key: "Clear".into(),
                },
            )
        }];
        let mut rt = InputRuntime::default();
        for (light, vel) in [
            (Light::Dim, 0),
            (Light::On, 127),
            (Light::Off, 0),
            (Light::On, 127),
            (Light::Dim, 0),
        ] {
            rt.key_lights.insert("Clear".into(), light);
            let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
            assert_eq!(fb[0].midi, vec![0x90, 94, vel], "{light:?}");
        }
    }

    #[test]
    fn section_colour_through_tick() {
        let show = sample_show();
        let st = EngineState {
            page: 1,
            ..Default::default()
        };
        let (slot, _) = first_exec(&show);
        let f1 = "Traktor Kontrol F1";
        let mut b = Binding {
            device: f1.into(),
            ..bind(
                Control::Note {
                    channel: 1,
                    number: 0,
                },
                InputTarget::ExecutorKey {
                    slot,
                    key: 0,
                    page: None,
                },
            )
        };
        b.color = Some([200, 100, 0]);
        // Shift (pads mode) and ring pads as the F1 default has them.
        let ring = Binding {
            device: f1.into(),
            ..bind(
                Control::Note {
                    channel: 1,
                    number: 0,
                },
                InputTarget::RingPad { index: 0 },
            )
        };
        let shift = Binding {
            device: f1.into(),
            ..bind(
                Control::Note {
                    channel: 1,
                    number: 19,
                },
                InputTarget::PadsMode,
            )
        };
        let bs = vec![b, ring, shift];
        let mut rt = InputRuntime::default();
        let (_, fb) = rt.tick(&show, &bs, &st, 0.02, &|_| true);
        let pad: Vec<_> = fb
            .iter()
            .filter(|f| f.midi.starts_with(&BRIDGE_COLOR))
            .collect();
        assert_eq!(pad.len(), 1, "{fb:?}");
        assert_eq!(
            pad[0].midi,
            [&BRIDGE_COLOR[..], &[0, 40, 20, 0, 0xf7]].concat()
        );
    }

    #[test]
    fn section_colour_four_levels() {
        let f1 = "Traktor Kontrol F1";
        let mut b = Binding {
            device: f1.into(),
            ..bind(
                Control::Note {
                    channel: 1,
                    number: 2,
                },
                InputTarget::Blackout,
            )
        };
        b.color = Some([200, 100, 0]);
        let pad = |l| feedback_message(&b, Look::light(l), true).unwrap();
        assert_eq!(
            pad(Light::Off),
            [&BRIDGE_COLOR[..], &[2, 12, 6, 0, 0xf7]].concat()
        );
        assert_eq!(
            pad(Light::Dim),
            [&BRIDGE_COLOR[..], &[2, 40, 20, 0, 0xf7]].concat()
        );
        assert_eq!(
            pad(Light::On),
            [&BRIDGE_COLOR[..], &[2, 100, 50, 0, 0xf7]].concat()
        );
        // A brightness-only button: faint, mid, full.
        b.control = Control::Note {
            channel: 1,
            number: 29,
        };
        let key = |l| feedback_message(&b, Look::light(l), true).unwrap()[2];
        assert_eq!(
            [key(Light::Off), key(Light::Dim), key(Light::On)],
            [6, 31, 127]
        );
    }

    #[test]
    fn controls_lock_blocks_input() {
        let show = sample_show();
        let mut st = EngineState::default();
        let dev = "Traktor Kontrol F1";
        let b = vec![Binding {
            device: dev.into(),
            ..bind(
                Control::Note {
                    channel: 1,
                    number: 0,
                },
                InputTarget::Blackout,
            )
        }];
        let mut rt = InputRuntime::default();
        rt.locked = true;
        let press = InputEvent::from_midi(dev, &[0x90, 0, 127]).unwrap();
        let release = InputEvent::from_midi(dev, &[0x80, 0, 0]).unwrap();
        rt.event(&show, &b, &mut st, &press, 0.0);
        rt.event(&show, &b, &mut st, &release, 0.1);
        assert!(!st.blackout, "a locked controller does nothing");
        rt.locked = false;
        rt.event(&show, &b, &mut st, &press, 0.2);
        assert!(st.blackout, "unlocked it works again");
    }

    #[test]
    fn controller_editor_blocks_input_and_lights_pads() {
        let show = sample_show();
        let mut st = EngineState::default();
        let f1 = "Traktor Kontrol F1";
        let b = vec![Binding {
            device: f1.into(),
            ..bind(
                Control::Note {
                    channel: 1,
                    number: 0,
                },
                InputTarget::Blackout,
            )
        }];
        let mut rt = InputRuntime::default();
        rt.set_edit(Some(vec![EditLight {
            device: f1.into(),
            control: Control::Note {
                channel: 1,
                number: 0,
            },
            color: Some([200, 0, 0]),
            selected: false,
        }]));
        let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
        let fb: Vec<_> = fb
            .into_iter()
            .filter(|f| !f.midi.starts_with(&BRIDGE_DISPLAY))
            .collect();
        assert_eq!(fb.len(), 1, "only the editor light, no binding feedback");
        assert_eq!(
            fb[0].midi,
            [&BRIDGE_COLOR[..], &[0, 33, 0, 0, 0xf7]].concat()
        );
        let press = InputEvent::from_midi(f1, &[0x90, 0, 127]).unwrap();
        rt.event(&show, &b, &mut st, &press, 0.0);
        assert!(!st.blackout, "input does nothing while the editor is open");
        assert!(rt.hw.contains_key(&(
            f1.to_string(),
            Control::Note {
                channel: 1,
                number: 0
            }
        )));
        // Not refreshed for 5 s: input works again, the pad light goes off.
        let (_, fb) = rt.tick(&show, &b, &st, 5.1, &|_| true);
        assert!(!rt.editing());
        let fb: Vec<_> = fb
            .into_iter()
            .filter(|f| f.midi.starts_with(&BRIDGE_COLOR))
            .collect();
        assert_eq!(
            fb[0].midi,
            [&BRIDGE_COLOR[..], &[0, 0, 0, 0, 0xf7]].concat()
        );
        rt.event(&show, &b, &mut st, &press, 0.1);
        assert!(st.blackout);
    }

    #[test]
    fn f1_display_shows_the_page() {
        let show = sample_show();
        let mut st = EngineState {
            page: 3,
            ..Default::default()
        };
        let b = vec![Binding {
            device: "Traktor Kontrol F1".into(),
            ..bind(
                Control::Cc {
                    channel: 1,
                    number: 1,
                },
                InputTarget::Encoder { index: 5 },
            )
        }];
        let mut rt = InputRuntime::default();
        let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
        assert_eq!(fb[0].midi, [&BRIDGE_DISPLAY[..], b" 3", &[0xf7]].concat());
        assert!(rt.tick(&show, &b, &st, 0.02, &|_| true).1.is_empty());
        st.page = 123;
        let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
        assert_eq!(fb[0].midi, [&BRIDGE_DISPLAY[..], b"23", &[0xf7]].concat());
    }

    #[test]
    fn executor_keys_dark_dim_on() {
        let show = sample_show();
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let (slot, id) = first_exec(&show);
        let f1 = "Traktor Kontrol F1";
        let note = |n| Control::Note {
            channel: 1,
            number: n,
        };
        let b = vec![
            Binding {
                device: f1.into(),
                ..bind(
                    note(0),
                    InputTarget::ExecutorKey {
                        slot,
                        key: 0,
                        page: None,
                    },
                )
            },
            Binding {
                device: f1.into(),
                ..bind(
                    note(1),
                    InputTarget::ExecutorKey {
                        slot: 999,
                        key: 0,
                        page: None,
                    },
                )
            },
        ];
        let mut rt = InputRuntime::default();
        let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
        assert_eq!(fb[0].midi, vec![0x90, 0, 8], "sequence on it: dim");
        assert_eq!(fb[1].midi, vec![0x90, 1, 0], "empty: dark");
        st.set_fader(&show, id, 1.0, 0.0).unwrap();
        let seq = EngineState::executor_sequence(&show, id).unwrap();
        if st.playbacks.contains_key(&seq) {
            let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
            assert_eq!(fb[0].midi, vec![0x90, 0, 127], "running: on");
        }
    }

    /// A show with Flash button executors at 101-116 playing the first
    /// sequence's copies, and the F1 default layout.
    fn ring_show() -> (Show, Vec<Binding>) {
        let mut show = sample_show();
        let seq = show.sequences[0].clone();
        for i in 0..16u16 {
            let mut s = seq.clone();
            s.id = 500 + i as u32;
            show.sequences.push(s);
            show.executors.push(crate::model::Executor {
                release: Default::default(),
                travel: Default::default(),
                id: 500 + i as u32,
                page: 1,
                slot: 201 + i,
                assignment: crate::Assignment::Sequence(500 + i as u32),
                fader: Default::default(),
                keys: vec![crate::model::KeyFunction::Flash],
                fixed: false,
                turns: Default::default(),
            });
        }
        let b = profile_for("Traktor Kontrol F1")
            .unwrap()
            .default_bindings("Traktor Kontrol F1");
        show.input.bindings = b.clone();
        (show, b)
    }

    fn f1_note(n: u8, on: bool) -> InputEvent {
        InputEvent::from_midi("Traktor Kontrol F1", &[0x90, n, if on { 127 } else { 0 }]).unwrap()
    }

    fn running(st: &EngineState, seq: u32) -> bool {
        st.playbacks.get(&seq).is_some_and(|p| p.release.is_none())
    }

    #[test]
    fn ring_pads_follow_pads_mode_and_ring_position() {
        let (mut show, b) = ring_show();
        let mut st = EngineState::default();
        let mut rt = InputRuntime::default();
        let ev = |rt: &mut InputRuntime, show: &Show, st: &mut EngineState, n, on, t| {
            rt.event(show, &b, st, &f1_note(n, on), t);
        };
        // Pads mode off: pad 1 is not a button executor.
        ev(&mut rt, &show, &mut st, 0, true, 0.0);
        assert!(!running(&st, 500));
        ev(&mut rt, &show, &mut st, 0, false, 0.1);
        // Tap Shift: latched; pad 1 flashes 101.
        ev(&mut rt, &show, &mut st, 19, true, 1.0);
        ev(&mut rt, &show, &mut st, 19, false, 1.1);
        assert!(rt.ring_on(&b, "Traktor Kontrol F1"));
        ev(&mut rt, &show, &mut st, 0, true, 1.2);
        assert!(running(&st, 500));
        ev(&mut rt, &show, &mut st, 0, false, 1.3);
        assert!(!running(&st, 500));
        // Pad 6 = second row, second column: 101 + 8 + 1 = 110.
        ev(&mut rt, &show, &mut st, 5, true, 1.4);
        assert!(running(&st, 509));
        ev(&mut rt, &show, &mut st, 5, false, 1.5);
        // Ring moved to 103: pad 1 is 103.
        let mut r = show.input.ring("Traktor Kontrol F1");
        r.origin = r.moved(2, 0, show.input.grid(), show.input.first());
        assert_eq!(r.origin, 203);
        show.input.put_ring(r);
        ev(&mut rt, &show, &mut st, 0, true, 1.6);
        assert!(running(&st, 502));
        ev(&mut rt, &show, &mut st, 0, false, 1.7);
        // Tap again: off.
        ev(&mut rt, &show, &mut st, 19, true, 2.0);
        ev(&mut rt, &show, &mut st, 19, false, 2.1);
        assert!(!rt.ring_on(&b, "Traktor Kontrol F1"));
    }

    #[test]
    fn holding_pads_mode_is_momentary_and_releases_reach_the_pressed_pad() {
        let (show, b) = ring_show();
        let mut st = EngineState::default();
        let mut rt = InputRuntime::default();
        let mut ev = |st: &mut EngineState, n, on, t| {
            rt.event(&show, &b, st, &f1_note(n, on), t);
        };
        ev(&mut st, 19, true, 0.0); // hold Shift
        ev(&mut st, 0, true, 0.5); // pad 1 = 101
        assert!(running(&st, 500));
        ev(&mut st, 19, false, 1.0); // let go of Shift, pad still held
        ev(&mut st, 0, false, 1.2); // the release still reaches 101
        assert!(!running(&st, 500));
        // Long hold without pads, released: not latched.
        ev(&mut st, 19, true, 2.0);
        ev(&mut st, 19, false, 3.0);
        assert!(!rt.ring_on(&b, "Traktor Kontrol F1"));
    }

    #[test]
    fn page_keys_show_what_their_page_holds() {
        let (mut show, _) = ring_show();
        // Page 2 has one sequence, page 3 only a fixed one, page 4 nothing.
        for (id, page, fixed) in [(600u32, 2u16, false), (601, 3, true)] {
            show.executors.push(crate::model::Executor {
                release: Default::default(),
                travel: Default::default(),
                id,
                page,
                slot: 201,
                assignment: crate::Assignment::Sequence(500),
                fader: Default::default(),
                keys: vec![crate::model::KeyFunction::Flash],
                fixed,
                turns: Default::default(),
            });
        }
        let mut st = EngineState::default();
        st.page = 1;
        assert_eq!(page_light(&show, &st, 1), Light::On, "current page");
        assert_eq!(page_light(&show, &st, 2), Light::Dim, "has executors");
        assert_eq!(page_light(&show, &st, 3), Light::Off, "fixed only");
        assert_eq!(page_light(&show, &st, 4), Light::Off, "empty");
        // Page + / -: from page 1, page 2 lies right; nothing left.
        assert_eq!(page_step_light(&show, &st, false), Light::Dim);
        assert_eq!(page_step_light(&show, &st, true), Light::On);
        st.page = 4;
        assert_eq!(
            page_step_light(&show, &st, true),
            Light::Dim,
            "nothing right"
        );
        assert_eq!(
            page_step_light(&show, &st, false),
            Light::On,
            "pages 1-2 left"
        );
    }

    #[test]
    fn empty_key_function_leaves_the_led_dark() {
        let (mut show, _) = ring_show();
        let id = show
            .executors
            .iter()
            .find(|e| e.slot == 101 && e.page == 1)
            .unwrap()
            .id;
        let b = vec![Binding {
            device: "Traktor Kontrol F1".into(),
            ..bind(
                Control::Note {
                    channel: 1,
                    number: 0,
                },
                InputTarget::ExecutorKey {
                    slot: 101,
                    key: 0,
                    page: None,
                },
            )
        }];
        let st = EngineState::default();
        let mut rt = InputRuntime::default();
        let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
        assert_eq!(fb[0].midi, vec![0x90, 0, 8], "Go key on a sequence: dim");
        show.executors.iter_mut().find(|e| e.id == id).unwrap().keys[0] =
            crate::model::KeyFunction::Empty;
        let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
        assert_eq!(fb[0].midi, vec![0x90, 0, 0], "Empty key: dark");
    }

    #[test]
    fn select_key_function_tells_the_screen_to_select_the_executor() {
        let (mut show, b) = ring_show();
        let e = show
            .executors
            .iter_mut()
            .find(|e| e.page == 1 && e.slot == 102)
            .unwrap();
        e.slot = 102;
        e.keys = vec![crate::model::KeyFunction::Select];
        let id = e.id;
        let mut st = EngineState::default();
        let mut rt = InputRuntime::default();
        // Pads mode off: pad 2 is executor 1.102 (F1 surface 1).
        let out = rt.event(&show, &b, &mut st, &f1_note(1, true), 0.0);
        assert_eq!(out, vec![ScreenEvent::Select { executor: id }]);
        assert!(rt
            .event(&show, &b, &mut st, &f1_note(1, false), 0.1)
            .is_empty());
        assert!(st.playbacks.is_empty(), "Select starts nothing");
        // Old shows: "select" is still SelectFixtures.
        let k: crate::model::KeyFunction = serde_json::from_str("\"select\"").unwrap();
        assert_eq!(k, crate::model::KeyFunction::SelectFixtures);
    }

    #[test]
    fn load_and_goto_keys_ask_the_screen_for_the_cue_list() {
        let (mut show, b) = ring_show();
        let e = show
            .executors
            .iter_mut()
            .find(|e| e.page == 1 && e.slot == 102)
            .unwrap();
        e.keys = vec![crate::model::KeyFunction::Load];
        let id = e.id;
        let mut st = EngineState::default();
        let mut rt = InputRuntime::default();
        let out = rt.event(&show, &b, &mut st, &f1_note(1, true), 0.0);
        assert_eq!(
            out,
            vec![ScreenEvent::CueList {
                executor: id,
                goto: false
            }]
        );
        assert!(rt
            .event(&show, &b, &mut st, &f1_note(1, false), 0.1)
            .is_empty());
        assert!(st.playbacks.is_empty(), "Load starts nothing");
        show.executors.iter_mut().find(|e| e.id == id).unwrap().keys =
            vec![crate::model::KeyFunction::Goto];
        let out = rt.event(&show, &b, &mut st, &f1_note(1, true), 0.2);
        assert_eq!(
            out,
            vec![ScreenEvent::CueList {
                executor: id,
                goto: true
            }]
        );
        assert_eq!(
            serde_json::to_value(&out[0]).unwrap(),
            serde_json::json!({"target": "cue_list", "executor": id, "goto": true})
        );
    }

    #[test]
    fn encoders_mode_nothing_switches_a_knob_off() {
        let show = sample_show();
        let (slot, id) = first_exec(&show);
        let knob = Binding {
            mode: InputMode::RelativeTwos,
            alt: Some(InputTarget::Nothing),
            ..bind(
                Control::Cc {
                    channel: 1,
                    number: 19,
                },
                InputTarget::ExecutorFader { slot, page: None },
            )
        };
        let mode = bind(
            Control::Note {
                channel: 1,
                number: 40,
            },
            InputTarget::EncodersMode,
        );
        let b = vec![knob, mode];
        let turn = InputEvent::from_midi("nano", &[0xb0, 19, 3]).unwrap();
        let mut st = EngineState::default();
        let mut rt = InputRuntime::default();
        rt.event(
            &show,
            &b,
            &mut st,
            &InputEvent::from_midi("nano", &[0x90, 40, 127]).unwrap(),
            0.1,
        );
        rt.event(
            &show,
            &b,
            &mut st,
            &InputEvent::from_midi("nano", &[0x90, 40, 0]).unwrap(),
            0.2,
        );
        assert!(rt.encoders.on());
        let before = fader_level(&show, &st, id);
        for i in 0..5 {
            assert!(rt
                .event(&show, &b, &mut st, &turn, 0.3 + i as f64 * 0.01)
                .is_empty());
        }
        assert_eq!(fader_level(&show, &st, id), before);
    }

    #[test]
    fn encoders_mode_turns_knobs_into_encoder_bar_encoders() {
        let show = sample_show();
        let (slot, _) = first_exec(&show);
        let knob = Binding {
            mode: InputMode::RelativeTwos,
            alt: Some(InputTarget::Encoder { index: 2 }),
            ..bind(
                Control::Cc {
                    channel: 1,
                    number: 19,
                },
                InputTarget::ExecutorFader { slot, page: None },
            )
        };
        let mode = bind(
            Control::Note {
                channel: 1,
                number: 40,
            },
            InputTarget::EncodersMode,
        );
        let b = vec![knob, mode];
        let note = |on: bool| {
            InputEvent::from_midi("nano", &[0x90, 40, if on { 127 } else { 0 }]).unwrap()
        };
        let turn = InputEvent::from_midi("nano", &[0xb0, 19, 3]).unwrap();
        let mut st = EngineState::default();
        let mut rt = InputRuntime::default();
        // Off: the knob plays its executor.
        assert!(rt.event(&show, &b, &mut st, &turn, 0.0).is_empty());
        // Tap the key: latched on, the knob is encoder 2.
        rt.event(&show, &b, &mut st, &note(true), 0.1);
        rt.event(&show, &b, &mut st, &note(false), 0.2);
        assert!(rt.encoders.on());
        let out = rt.event(&show, &b, &mut st, &turn, 0.3);
        assert!(matches!(out[..], [ScreenEvent::Encoder { index: 2, delta }] if delta > 0.0));
        // Tap again: off.
        rt.event(&show, &b, &mut st, &note(true), 0.4);
        rt.event(&show, &b, &mut st, &note(false), 0.5);
        assert!(!rt.encoders.on());
        // Hold + turn: on only while held, release does not latch.
        rt.event(&show, &b, &mut st, &note(true), 1.0);
        let out = rt.event(&show, &b, &mut st, &turn, 1.1);
        assert_eq!(out.len(), 1);
        rt.event(&show, &b, &mut st, &note(false), 1.2);
        assert!(!rt.encoders.on());
    }

    #[test]
    fn encoders_mode_rings_charge_up_then_blink_on_programmer_values() {
        let show = sample_show();
        let (slot, _) = first_exec(&show);
        let knob = Binding {
            mode: InputMode::RelativeTwos,
            ring: Some(RingOut::Mackie),
            alt: Some(InputTarget::Encoder { index: 1 }),
            ..bind(
                Control::Cc {
                    channel: 1,
                    number: 16,
                },
                InputTarget::ExecutorFader { slot, page: None },
            )
        };
        let b = vec![knob.clone()];
        let st = EngineState::default();
        let mut rt = InputRuntime::default();
        rt.encoders.latched = true;
        let ring = |rt: &mut InputRuntime, dt: f32| {
            let (_, fb) = rt.tick(&show, &b, &st, dt, &|_| true);
            fb.into_iter().map(|f| f.midi).last()
        };
        let full = ring_message(&knob, RingLook::Fill(1.0));
        assert_ne!(ring(&mut rt, 0.1), full, "charging");
        assert_eq!(ring(&mut rt, 1.0), full);
        rt.encoders_marked = vec![1];
        let mut seen = Vec::new();
        for _ in 0..40 {
            if let Some(m) = ring(&mut rt, 0.05) {
                seen.push(m);
            }
        }
        assert!(
            seen.contains(&ring_message(&knob, RingLook::Off).unwrap()),
            "blinks"
        );
    }

    #[test]
    fn a_popup_borrows_the_controls_of_the_executor_that_opened_it() {
        let mut show = sample_show();
        let (slot, id) = first_exec(&show);
        show.executors.iter_mut().find(|e| e.id == id).unwrap().keys =
            vec![crate::model::KeyFunction::Load];
        let key = bind(
            Control::Note {
                channel: 1,
                number: 35,
            },
            InputTarget::ExecutorKey {
                slot,
                key: 0,
                page: None,
            },
        );
        let knob = Binding {
            mode: InputMode::RelativeTwos,
            ..bind(
                Control::Cc {
                    channel: 1,
                    number: 19,
                },
                InputTarget::ExecutorFader { slot, page: None },
            )
        };
        let b = vec![key, knob];
        let note = |on: bool| {
            InputEvent::from_midi("nano", &[0x90, 35, if on { 127 } else { 0 }]).unwrap()
        };
        let mut st = EngineState::default();
        let mut rt = InputRuntime::default();
        let out = rt.event(&show, &b, &mut st, &note(true), 0.0);
        assert_eq!(
            out,
            vec![ScreenEvent::CueList {
                executor: id,
                goto: false
            }]
        );
        // The screen opened the list from this executor.
        rt.set_grab(Some(id));
        assert!(rt.event(&show, &b, &mut st, &note(false), 0.1).is_empty());
        let level = st.fader(id);
        let out = rt.event(&show, &b, &mut st, &cc(19, 1), 0.2);
        assert_eq!(out.len(), 1);
        assert!(matches!(out[0], ScreenEvent::Encoder { index: 9, delta } if delta > 0.0));
        let out = rt.event(&show, &b, &mut st, &cc(19, 127), 0.3);
        assert!(matches!(out[0], ScreenEvent::Encoder { index: 9, delta } if delta < 0.0));
        assert_eq!(st.fader(id), level, "the fader did not move");
        let out = rt.event(&show, &b, &mut st, &note(true), 0.4);
        assert_eq!(
            out,
            vec![ScreenEvent::Key {
                key: "Cursor tap".into(),
                pressed: true
            }]
        );
        assert!(rt.event(&show, &b, &mut st, &note(false), 0.5).is_empty());
        assert!(st.playbacks.is_empty());
        // Closed: the knob moves the fader again.
        rt.set_grab(None);
        assert!(rt.event(&show, &b, &mut st, &cc(19, 123), 0.6).is_empty());
        assert_ne!(st.fader(id), level, "fader {level}");
        // A screen that stops refreshing lets go after 5 s.
        rt.set_grab(Some(id));
        rt.tick(&show, &b, &st, 6.0, &|_| true);
        assert_eq!(rt.grabbed(), None);
    }

    #[test]
    fn pads_name_their_executor_while_a_command_is_typed() {
        let (show, b) = ring_show();
        let mut st = EngineState::default();
        let mut rt = InputRuntime::default();
        rt.typing = true;
        // Pads mode off: pad 2 is executor 1.102.
        let out = rt.event(&show, &b, &mut st, &f1_note(1, true), 0.0);
        assert_eq!(
            out,
            vec![ScreenEvent::Object {
                text: "Executor 1.102".into()
            }]
        );
        assert!(rt
            .event(&show, &b, &mut st, &f1_note(1, false), 0.1)
            .is_empty());
        // Ring pad 1 = 201 (the Buttons surface).
        rt.event(&show, &b, &mut st, &f1_note(19, true), 0.2);
        rt.event(&show, &b, &mut st, &f1_note(19, false), 0.3);
        let out = rt.event(&show, &b, &mut st, &f1_note(0, true), 0.4);
        assert_eq!(
            out,
            vec![ScreenEvent::Object {
                text: "Executor 1.201".into()
            }]
        );
        rt.event(&show, &b, &mut st, &f1_note(0, false), 0.5);
        assert!(!running(&st, 500), "named, not pressed");
    }

    #[test]
    fn ring_moves_stay_on_the_grid() {
        let r = Ring::new("d", 101);
        assert_eq!(r.moved(-1, -1, 8, 101), 101);
        assert_eq!(
            r.moved(9, 0, 8, 101),
            105,
            "4 wide on an 8 wide grid: last start column 5"
        );
        assert_eq!(r.moved(0, 2, 8, 101), 117);
        assert_eq!(r.slot(15, 8), Some(101 + 3 * 8 + 3));
        assert_eq!(r.slot(16, 8), None);
    }

    #[test]
    fn kontrol_f1_default_layout() {
        let p = profile_for("Traktor Kontrol F1").unwrap();
        let b = p.default_bindings("Traktor Kontrol F1");
        assert_eq!(b.len(), 4 * 7 + 1 + 7 + 16 + 1);
        // One binding per hardware control and layer (ring pad or not).
        for (i, x) in b.iter().enumerate() {
            assert!(
                !b[..i]
                    .iter()
                    .any(|y| y.control == x.control
                        && y.target.is_ring_pad() == x.target.is_ring_pad()),
                "{:?}",
                x.control
            );
        }
        let pad5 = b
            .iter()
            .find(|x| x.name.as_deref() == Some("Pad 5"))
            .unwrap();
        assert_eq!(
            pad5.target,
            InputTarget::ExecutorKey {
                slot: 105,
                key: 0,
                page: None
            }
        );
        // The Browse encoder turns the focused value; its push is Calc.
        let enc = b
            .iter()
            .find(|x| x.name.as_deref() == Some("Encoder"))
            .unwrap();
        assert_eq!(enc.target, InputTarget::Encoder { index: 0 });
        let push = b
            .iter()
            .find(|x| x.name.as_deref() == Some("Encoder push"))
            .unwrap();
        assert_eq!(push.target, InputTarget::Key { key: "Calc".into() });
        let browse = b
            .iter()
            .find(|x| x.name.as_deref() == Some("Browse"))
            .unwrap();
        assert_eq!(
            browse.target,
            InputTarget::Key {
                key: "Clear".into()
            }
        );
        assert!(profile_for("X-Touch")
            .unwrap()
            .default_bindings("X-Touch")
            .is_empty());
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

    #[test]
    fn xtouch_encoder_turns_both_ways_and_lights_its_ring() {
        let show = sample_show();
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let (slot, id) = first_exec(&show);
        let turn = |v: u8| InputEvent::from_midi("X-TOUCH COMPACT", &[0xb0, 16, v]).unwrap();
        // Learn knows it from the first click.
        let mut rt = InputRuntime::default();
        rt.learn(true);
        rt.event(&show, &[], &mut st, &turn(1), 0.0);
        let l = rt.learned.clone().unwrap();
        assert_eq!(
            (l.detected, l.mode, l.settled),
            ("encoder", InputMode::RelativeSigned, true)
        );
        rt.learn(false);
        let on = |slot| {
            vec![Binding {
                device: l.device.clone(),
                mode: l.mode,
                ..bind(
                    l.control.clone(),
                    InputTarget::ExecutorFader { slot, page: None },
                )
            }]
        };
        let b = on(slot);
        st.set_fader(&show, id, 0.5, 0.0).unwrap();
        let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
        assert_eq!(fb[0].midi, vec![0xb0, 48, 0x26]);
        rt.event(&show, &b, &mut st, &turn(1), 0.0);
        assert!((st.fader(id) - 0.51).abs() < 1e-5);
        rt.event(&show, &b, &mut st, &turn(65), 0.0);
        rt.event(&show, &b, &mut st, &turn(65), 0.0);
        assert!((st.fader(id) - 0.49).abs() < 1e-5);
        st.set_fader(&show, id, 1.0, 0.0).unwrap();
        let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
        assert_eq!(fb[0].midi, vec![0xb0, 48, 0x2b]);
        // No executor there: dark.
        let (_, fb) = rt.tick(&show, &on(9999), &st, 0.02, &|_| true);
        assert_eq!(fb[0].midi, vec![0xb0, 48, 0]);
    }

    #[test]
    fn ring_look_follows_the_executor_function() {
        let mut show = sample_show();
        let (slot, id) = first_exec(&show);
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let turn = |v: u8| InputEvent::from_midi("X-TOUCH", &[0xb0, 16, v]).unwrap();
        let b = vec![Binding {
            device: "X-TOUCH".into(),
            mode: InputMode::RelativeSigned,
            ..bind(
                Control::Cc {
                    channel: 1,
                    number: 16,
                },
                InputTarget::ExecutorFader { slot, page: None },
            )
        }];
        assert_eq!(b[0].ring_out(), RingOut::Mackie);
        let mut rt = InputRuntime::default();
        let ring = |rt: &mut InputRuntime, show: &Show, st: &EngineState, b: &[Binding]| {
            let (_, fb) = rt.tick(show, b, st, 0.02, &|_| true);
            fb.last().map(|f| f.midi[2])
        };
        // Speed on the fader: lit from the centre, 50 % = centre LED.
        show.executors
            .iter_mut()
            .find(|e| e.id == id)
            .unwrap()
            .fader = crate::FaderFunction::Speed;
        st.set_fader(&show, id, 0.5, 0.0).unwrap();
        assert_eq!(ring(&mut rt, &show, &st, &b), Some(0x10 | 6));
        // Turn set to keys: one dot at the current cue; a click flashes its side.
        let e = show.executors.iter_mut().find(|e| e.id == id).unwrap();
        e.turns.turn = crate::TurnAction::Keys {
            left: crate::KeyFunction::GoBack,
            right: crate::KeyFunction::Go,
        };
        assert_eq!(ring(&mut rt, &show, &st, &b), Some(0));
        rt.event(&show, &b, &mut st, &turn(1), 0.0);
        assert_eq!(ring(&mut rt, &show, &st, &b), Some(0x10 | 11));
        let mut last = None;
        for _ in 0..10 {
            last = ring(&mut rt, &show, &st, &b).or(last);
        }
        let seq = match show.executor(id).unwrap().assignment {
            crate::Assignment::Sequence(q) => q,
            _ => unreachable!(),
        };
        let n = show.sequence(seq).unwrap().cues.len();
        let cue = st.playbacks[&seq].cue;
        let want = (cue as f32 / (n.max(2) - 1) as f32 * 10.0).round() as u8 + 1;
        assert_eq!(last, Some(want));
        // A plain CC device with Ring = Value: the value on its own CC.
        let v = vec![Binding {
            ring: Some(RingOut::Value),
            mode: InputMode::RelativeTwos,
            ..bind(
                Control::Cc {
                    channel: 1,
                    number: 5,
                },
                InputTarget::GrandMaster,
            )
        }];
        st.set_grand_master(1.0);
        let (_, fb) = rt.tick(&show, &v, &st, 0.02, &|_| true);
        assert_eq!(fb[0].midi, vec![0xb0, 5, 127]);
    }

    /// Runs `seconds` of ticks; what was sent to the device.
    fn run(
        rt: &mut InputRuntime,
        show: &Show,
        b: &[Binding],
        st: &EngineState,
        seconds: f32,
    ) -> Vec<Vec<u8>> {
        (0..(seconds / 0.02).round() as usize)
            .flat_map(|_| rt.tick(show, b, st, 0.02, &|_| true).1)
            .map(|f| f.midi)
            .collect()
    }

    fn motor_fader(slot: u16) -> Vec<Binding> {
        vec![Binding {
            device: "X-TOUCH".into(),
            ..bind(
                Control::PitchBend { channel: 1 },
                InputTarget::ExecutorFader { slot, page: None },
            )
        }]
    }
    fn xt(midi: [u8; 3]) -> InputEvent {
        InputEvent::from_midi("X-TOUCH", &midi).unwrap()
    }

    /// Moriz, 16 Dec: faders went back to 0 after every move. A released
    /// Mackie fader goes to the last position it was sent.
    #[test]
    fn motor_fader_stays_where_the_hand_left_it() {
        let show = sample_show();
        let (slot, id) = first_exec(&show);
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let b = motor_fader(slot);
        let mut rt = InputRuntime::default();
        st.set_fader(&show, id, 0.0, 0.0).unwrap();
        run(&mut rt, &show, &b, &st, 2.0);
        // No touch reported: nothing while it moves, its position at rest.
        for msb in [20, 40, 60] {
            rt.event(&show, &b, &mut st, &xt([0xe0, 0, msb]), 0.0);
            assert!(run(&mut rt, &show, &b, &st, 0.1).is_empty());
        }
        assert_eq!(run(&mut rt, &show, &b, &st, 1.0), vec![vec![0xe0, 0, 60]]);
        // A hand on it: its own position, so it stays there when let go.
        rt.event(&show, &b, &mut st, &xt([0x90, 104, 127]), 0.0);
        rt.event(&show, &b, &mut st, &xt([0xe0, 0, 80]), 0.0);
        assert_eq!(run(&mut rt, &show, &b, &st, 0.04), vec![vec![0xe0, 0, 80]]);
        rt.event(&show, &b, &mut st, &xt([0x90, 104, 0]), 0.0);
        assert_eq!(run(&mut rt, &show, &b, &st, 0.2), vec![vec![0xe0, 0, 80]]);
        // The console moves it back to where it was sent before the hand.
        rt.event(&show, &b, &mut st, &xt([0xe0, 0, 100]), 0.0);
        run(&mut rt, &show, &b, &st, 0.04);
        st.set_fader(&show, id, (80 << 7) as f32 / 16383.0, 0.0)
            .unwrap();
        assert_eq!(run(&mut rt, &show, &b, &st, 0.02), vec![vec![0xe0, 0, 80]]);
    }

    #[test]
    fn motor_travel_does_not_move_the_console() {
        let show = sample_show();
        let (slot, id) = first_exec(&show);
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let b = motor_fader(slot);
        let mut rt = InputRuntime::default();
        rt.event(&show, &b, &mut st, &xt([0x90, 104, 127]), 0.0);
        rt.event(&show, &b, &mut st, &xt([0xe0, 0, 100]), 0.0);
        rt.event(&show, &b, &mut st, &xt([0x90, 104, 0]), 0.0);
        run(&mut rt, &show, &b, &st, 2.0);
        // Sent to the bottom; reports on the way and stops just above it.
        st.set_fader(&show, id, 0.0, 0.0).unwrap();
        assert_eq!(run(&mut rt, &show, &b, &st, 0.02), vec![vec![0xe0, 0, 0]]);
        for msb in [60, 20, 2] {
            rt.event(&show, &b, &mut st, &xt([0xe0, 0, msb]), 0.0);
            assert!(run(&mut rt, &show, &b, &st, 0.06).is_empty());
        }
        assert_eq!(st.fader(id), 0.0);
        // A hand on it counts at once, also while the motor runs.
        rt.event(&show, &b, &mut st, &xt([0x90, 104, 127]), 0.0);
        rt.event(&show, &b, &mut st, &xt([0xe0, 0, 64]), 0.0);
        assert!((st.fader(id) - 0.5).abs() < 0.01);
    }

    /// Moriz, 17 Dec: a dimmer at half travel is full halfway up; pushed
    /// higher it stays full, and let go the motor takes it back to the line.
    /// Nothing pulls at the hand while it is on it.
    #[test]
    fn half_travel_is_full_halfway_and_glides_back() {
        let mut show = sample_show();
        let (slot, id) = first_exec(&show);
        show.executors
            .iter_mut()
            .find(|e| e.id == id)
            .unwrap()
            .travel = crate::model::Travel::new(0.5);
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let b = motor_fader(slot);
        let mut rt = InputRuntime::default();
        st.set_fader(&show, id, 0.0, 0.0).unwrap();
        run(&mut rt, &show, &b, &st, 1.0);
        rt.event(&show, &b, &mut st, &xt([0x90, 104, 127]), 0.0);
        // A quarter of the way up = half.
        rt.event(&show, &b, &mut st, &xt([0xe0, 0, 32]), 0.0);
        assert!((st.fader(id) - 0.5).abs() < 0.01);
        // Above the line: full, and while held the motor only gets where
        // the hand is, nothing that pulls.
        rt.event(&show, &b, &mut st, &xt([0xe0, 0, 100]), 0.0);
        assert_eq!(st.fader(id), 1.0);
        assert_eq!(run(&mut rt, &show, &b, &st, 1.0), vec![vec![0xe0, 0, 100]]);
        // Let go: back to the line (half of 16383).
        rt.event(&show, &b, &mut st, &xt([0x90, 104, 0]), 0.0);
        assert_eq!(run(&mut rt, &show, &b, &st, 0.02), vec![vec![0xe0, 0, 64]]);
        // A last report after the hand left doesn't hold the motor back.
        assert!(run(&mut rt, &show, &b, &st, 1.5).is_empty());
        rt.event(&show, &b, &mut st, &xt([0x90, 104, 127]), 0.0);
        rt.event(&show, &b, &mut st, &xt([0xe0, 0, 110]), 0.0);
        rt.event(&show, &b, &mut st, &xt([0x90, 104, 0]), 0.0);
        rt.event(&show, &b, &mut st, &xt([0xe0, 0, 111]), 0.0);
        assert_eq!(run(&mut rt, &show, &b, &st, 0.02), vec![vec![0xe0, 0, 64]]);
        // The motor passing on its way down is not a hand.
        for msb in [90, 75, 64] {
            rt.event(&show, &b, &mut st, &xt([0xe0, 0, msb]), 0.0);
            assert!(run(&mut rt, &show, &b, &st, 0.04).is_empty());
        }
        assert_eq!(st.fader(id), 1.0);
        // The console sets half: the motor goes a quarter up.
        st.set_fader(&show, id, 0.5, 0.0).unwrap();
        assert_eq!(run(&mut rt, &show, &b, &st, 0.02), vec![vec![0xe0, 0, 32]]);
    }

    /// A learned range also places the motor (it used to go only one way).
    #[test]
    fn learned_range_places_the_motor() {
        let show = sample_show();
        let (slot, id) = first_exec(&show);
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let mut b = motor_fader(slot);
        b[0].range = Some([0.0, 0.5]);
        let mut rt = InputRuntime::default();
        st.set_fader(&show, id, 1.0, 0.0).unwrap();
        assert_eq!(run(&mut rt, &show, &b, &st, 0.02), vec![vec![0xe0, 0, 64]]);
    }

    /// An X-Touch fader as the hardware does it: let go, it drives to the
    /// last position it was sent, reporting where it passes. What Pult
    /// sends arrives two ticks late (a screen forwards it).
    struct XTouchFader {
        pos: u8,
        target: u8,
        held: bool,
        wire: std::collections::VecDeque<Vec<Vec<u8>>>,
        /// Highest it went since it was last let go.
        peak: u8,
    }
    impl XTouchFader {
        fn new(at: u8) -> Self {
            XTouchFader {
                pos: at,
                target: at,
                held: false,
                wire: vec![vec![], vec![]].into(),
                peak: 0,
            }
        }
        /// One 20 ms tick; `hand`: where a finger on it is now.
        fn tick(
            &mut self,
            rt: &mut InputRuntime,
            show: &Show,
            b: &[Binding],
            st: &mut EngineState,
            hand: Option<u8>,
            now: f64,
        ) {
            if hand.is_some() != self.held {
                self.held = hand.is_some();
                self.peak = 0;
                let vel = if self.held { 127 } else { 0 };
                rt.event(show, b, st, &xt([0x90, 104, vel]), now);
            }
            let to = hand.unwrap_or(self.pos + (self.target.saturating_sub(self.pos)).min(8));
            let to = match hand {
                None if self.target < self.pos => self.pos - (self.pos - self.target).min(8),
                _ => to,
            };
            if to != self.pos {
                self.pos = to;
                rt.event(show, b, st, &xt([0xe0, 0, to]), now);
            }
            self.peak = self.peak.max(self.pos);
            let sent = rt.tick(show, b, st, 0.02, &|_| true).1;
            self.wire
                .push_back(sent.into_iter().map(|f| f.midi).collect());
            for m in self.wire.pop_front().unwrap() {
                if m[0] == 0xe0 {
                    self.target = m[2];
                }
            }
        }
    }

    /// Moriz, 22 Dec: a fader pulled from the top to the bottom ran back up
    /// by itself and then down again.
    #[test]
    fn motor_fader_pulled_down_does_not_run_back_up() {
        let show = sample_show();
        let (slot, id) = first_exec(&show);
        let b = motor_fader(slot);
        // Ticks the pull takes (slow and fast), and rest before letting go.
        for (ticks, rest) in [(40u32, 10), (20, 0), (8, 0), (3, 0)] {
            let mut st = EngineState {
                page: 1,
                ..Default::default()
            };
            let mut rt = InputRuntime::default();
            st.set_fader(&show, id, 1.0, 0.0).unwrap();
            let mut hw = XTouchFader::new(127);
            let mut now = 0.0;
            let mut go = |hw: &mut XTouchFader, st: &mut EngineState, hand| {
                now += 0.02;
                hw.tick(&mut rt, &show, &b, st, hand, now);
            };
            for _ in 0..60 {
                go(&mut hw, &mut st, None);
            }
            for i in 0..=ticks {
                go(&mut hw, &mut st, Some((127 - 127 * i / ticks) as u8));
            }
            for _ in 0..rest {
                go(&mut hw, &mut st, Some(0));
            }
            assert_eq!(st.fader(id), 0.0);
            let mut top = 0.0f32;
            for _ in 0..100 {
                go(&mut hw, &mut st, None);
                top = top.max(st.fader(id));
            }
            println!(
                "pull {ticks}+{rest}: motor up to {}, console up to {top}",
                hw.peak
            );
            assert_eq!(top, 0.0, "the motor's own way moved the console");
            assert!(hw.peak <= 24, "ran back up to {}", hw.peak);
            assert_eq!(hw.pos, 0);
        }
    }

    /// Executor On release: the X-Touch's touch notes say when the hand
    /// leaves; the fader goes back to 50 % and the motor follows.
    #[test]
    fn motor_fader_goes_back_on_release() {
        let mut show = sample_show();
        let (slot, id) = first_exec(&show);
        show.executors
            .iter_mut()
            .find(|e| e.id == id)
            .unwrap()
            .release = crate::model::FaderRelease::Middle;
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let b = motor_fader(slot);
        let mut rt = InputRuntime::default();
        st.set_fader(&show, id, 0.5, 0.0).unwrap();
        run(&mut rt, &show, &b, &st, 2.0);
        rt.event(&show, &b, &mut st, &xt([0x90, 104, 127]), 0.0);
        rt.event(&show, &b, &mut st, &xt([0xe0, 0, 110]), 0.0);
        assert!(st.fader(id) > 0.8);
        rt.event(&show, &b, &mut st, &xt([0x90, 104, 0]), 0.0);
        assert_eq!(st.fader(id), 0.5);
        let sent = run(&mut rt, &show, &b, &st, 0.05);
        assert_eq!(
            sent.last().map(|m| m[2]),
            Some(64),
            "motor sent to the middle"
        );
    }

    /// On release "Double tap": a drag stays, one tap does nothing, two
    /// quick taps go to 50 % and the motor follows.
    #[test]
    fn motor_fader_double_tap_goes_to_the_middle() {
        let mut show = sample_show();
        let (slot, id) = first_exec(&show);
        show.executors
            .iter_mut()
            .find(|e| e.id == id)
            .unwrap()
            .release = crate::model::FaderRelease::DoubleTap;
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let b = motor_fader(slot);
        let mut rt = InputRuntime::default();
        st.set_fader(&show, id, 0.5, 0.0).unwrap();
        run(&mut rt, &show, &b, &st, 2.0);
        let drag = |rt: &mut InputRuntime, st: &mut EngineState, t: f64| {
            rt.event(&show, &b, st, &xt([0x90, 104, 127]), t);
            rt.event(&show, &b, st, &xt([0xe0, 0, 70]), t + 0.05);
            rt.event(&show, &b, st, &xt([0xe0, 0, 110]), t + 0.1);
            rt.event(&show, &b, st, &xt([0x90, 104, 0]), t + 0.15);
        };
        let tap = |rt: &mut InputRuntime, st: &mut EngineState, t: f64| {
            rt.event(&show, &b, st, &xt([0x90, 104, 127]), t);
            // The finger nudges it a hair.
            rt.event(&show, &b, st, &xt([0xe0, 0, 110]), t + 0.02);
            rt.event(&show, &b, st, &xt([0xe0, 0, 111]), t + 0.04);
            rt.event(&show, &b, st, &xt([0x90, 104, 0]), t + 0.1);
        };
        // Two quick drags stay, and a drag is not the first of two taps.
        drag(&mut rt, &mut st, 1.0);
        drag(&mut rt, &mut st, 1.3);
        tap(&mut rt, &mut st, 1.6);
        assert!(st.fader(id) > 0.8);
        // Two slow taps stay.
        tap(&mut rt, &mut st, 3.0);
        tap(&mut rt, &mut st, 4.0);
        assert!(st.fader(id) > 0.8);
        // Locked controls do nothing.
        rt.locked = true;
        tap(&mut rt, &mut st, 6.0);
        tap(&mut rt, &mut st, 6.25);
        rt.locked = false;
        assert!(st.fader(id) > 0.8);
        // A double tap goes back.
        tap(&mut rt, &mut st, 8.0);
        assert!(st.fader(id) > 0.8);
        tap(&mut rt, &mut st, 8.25);
        assert_eq!(st.fader(id), 0.5);
        let sent = run(&mut rt, &show, &b, &st, 0.05);
        assert_eq!(sent.last().map(|m| m[2]), Some(64), "motor follows");
    }

    /// Any controller: a fader binding's learned touch message does the same.
    #[test]
    fn learned_touch_releases_a_fader() {
        let mut show = sample_show();
        let (slot, id) = first_exec(&show);
        show.executors
            .iter_mut()
            .find(|e| e.id == id)
            .unwrap()
            .release = crate::model::FaderRelease::Zero;
        let mut st = EngineState {
            page: 1,
            ..Default::default()
        };
        let mut b = bind(
            Control::Cc {
                channel: 1,
                number: 0,
            },
            InputTarget::ExecutorFader { slot, page: None },
        );
        b.touch = Some(Control::Note {
            channel: 1,
            number: 5,
        });
        let b = vec![b];
        let mut rt = InputRuntime::default();
        let note = |v: u8| InputEvent::from_midi("nano", &[0x90, 5, v]).unwrap();
        st.set_fader(&show, id, 0.0, 0.0).unwrap();
        rt.event(&show, &b, &mut st, &note(127), 0.0);
        rt.event(&show, &b, &mut st, &cc(0, 0), 0.0);
        rt.event(&show, &b, &mut st, &cc(0, 90), 0.0);
        assert!(st.fader(id) > 0.6);
        rt.event(&show, &b, &mut st, &note(0), 0.0);
        assert_eq!(st.fader(id), 0.0);
        // Stay (the default): letting go changes nothing.
        show.executors
            .iter_mut()
            .find(|e| e.id == id)
            .unwrap()
            .release = crate::model::FaderRelease::Stay;
        rt.event(&show, &b, &mut st, &note(127), 0.0);
        rt.event(&show, &b, &mut st, &cc(0, 10), 0.0);
        rt.event(&show, &b, &mut st, &cc(0, 60), 0.0);
        let at = st.fader(id);
        rt.event(&show, &b, &mut st, &note(0), 0.0);
        assert_eq!(st.fader(id), at);
    }

    #[test]
    fn learn_takes_the_fader_not_its_touch() {
        let show = sample_show();
        let mut st = EngineState::default();
        let mut rt = InputRuntime::default();
        rt.learn(true);
        rt.event(&show, &[], &mut st, &xt([0x90, 104, 127]), 0.0);
        assert!(rt.learned.is_none());
        rt.event(&show, &[], &mut st, &xt([0xe0, 0, 20]), 0.0);
        assert_eq!(
            rt.learned.unwrap().control,
            Control::PitchBend { channel: 1 }
        );
    }

    #[test]
    fn learn_settles_once_the_encoder_turned_both_ways() {
        let show = sample_show();
        let mut st = EngineState::default();
        let mut rt = InputRuntime::default();
        let mut learn = |values: &[u8]| {
            rt.learn(true);
            for v in values {
                let ev = InputEvent::from_midi("Some encoder", &[0xb0, 5, *v]).unwrap();
                rt.event(&show, &[], &mut st, &ev, 0.0);
            }
            let l = rt.learned.clone().unwrap();
            (l.mode, l.settled)
        };
        assert!(!learn(&[1]).1);
        assert!(!learn(&[1, 1, 1]).1);
        assert_eq!(learn(&[1, 1, 65]), (InputMode::RelativeSigned, true));
        assert_eq!(learn(&[1, 1, 127]), (InputMode::RelativeTwos, true));
        assert_eq!(learn(&[65, 65, 63]), (InputMode::RelativeOffset, true));
        assert_eq!(learn(&[20, 30, 40]), (InputMode::Auto, true));
    }
}

#[cfg(test)]
mod range_tests {
    use super::*;

    #[test]
    fn learned_range_stretches_absolute_values() {
        let b = Binding {
            touch: None,
            device: "F1".into(),
            control: Control::Cc {
                channel: 0,
                number: 1,
            },
            target: InputTarget::GrandMaster,
            mode: InputMode::Auto,
            feedback: None,
            name: None,
            surface: None,
            color: None,
            range: Some([0.01, 0.9]),
            ring: None,
            alt: None,
        };
        let ev = |v: f32| InputEvent {
            device: "F1".into(),
            control: b.control.clone(),
            value: v,
            raw: 0,
        };
        assert_eq!(b.ranged(&ev(0.0002)).value, 0.0);
        assert_eq!(b.ranged(&ev(0.95)).value, 1.0);
        assert!((b.ranged(&ev(0.455)).value - 0.5).abs() < 1e-4);
    }
}
