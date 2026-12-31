//! Runtime state: everything that changes while playing but is not saved in
//! the show file. Mutations happen through methods here; the render reads
//! state without changing it.

use crate::attribute::{Attribute, PresetKind};
use crate::edit::Renumber;
use crate::matricks::Matricks;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How close to 0 or 1 an executor fader counts as at that end.
const FADER_END: f32 = 0.002;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineState {
    pub programmer: Programmer,
    /// Running sequences.
    pub playbacks: BTreeMap<SequenceId, Playback>,
    /// Fader position per executor, 0.0..=1.0.
    pub faders: BTreeMap<ExecutorId, f32>,
    pub grand_master: f32,
    pub blackout: bool,
    /// Monotonic counter; each Go takes the next value so LTP knows which
    /// playback was triggered last.
    pub trigger_counter: u64,
    /// Executor page that slot-addressed commands act on.
    #[serde(default = "first_page")]
    pub page: u16,
    /// Sequences whose Swap key is held: every other sequence's intensity
    /// is 0 while this is not empty.
    #[serde(default)]
    pub swap: BTreeSet<SequenceId>,
    /// Executor keys held down on executors with a hold + turn layer
    /// (`Turns::hold`): true once the encoder was turned meanwhile.
    #[serde(skip)]
    pub held_turn: BTreeMap<ExecutorId, bool>,
    /// MA3 Blind: the programmer is not sent to stage. UIs show what it
    /// would look like from the blind frame (see [`EngineState::blind_state`]).
    #[serde(default)]
    pub blind: bool,
    /// MA3 Highlight: the active selection (the stepped fixture while
    /// stepping) goes to full intensity and open white on stage. Not stored.
    #[serde(default)]
    pub highlight: bool,
    /// MA3 Freeze: output holds the last frame (pultd stops rendering).
    #[serde(default)]
    pub freeze: bool,
    /// A cue shown in the blind frame as if its sequence sat on it, with
    /// the stage left alone (MA3 Preview).
    #[serde(default)]
    pub preview: Option<PreviewCue>,
    /// Programmer fade time, seconds: changes the programmer makes on
    /// stage fade over this long (MA3 programmer time). 0 = snap.
    #[serde(default)]
    pub programmer_fade: f32,
    /// Running programmer fades, from the stage value at the change.
    #[serde(skip)]
    pub transitions: BTreeMap<(FixtureId, Attribute), Transition>,
    /// BPM learned (tapped) or set per speed master (1-16).
    #[serde(default)]
    pub speed_bpm: BTreeMap<SpeedMasterId, f32>,
    /// Where a speed master's BPM comes from; missing = Manual (Learn,
    /// typed BPM). A master on Link follows the Ableton Link session.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bpm_source: BTreeMap<SpeedMasterId, BpmSource>,
    /// Fader level per speed master (1-16), from any executor it is
    /// assigned to. Missing = 50% (normal speed).
    #[serde(default)]
    pub speed_levels: BTreeMap<SpeedMasterId, f32>,
    /// Master levels to go back to when a held Flash / Black key is let go.
    #[serde(skip)]
    pub master_held: BTreeMap<ExecutorId, f32>,
    /// Knobs that are a second function of a sequence's executor (a strip
    /// knob on a controller): its own Speed and Rate, 0..1, 0.5 = normal.
    /// Missing = normal.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub seq_speed: BTreeMap<SequenceId, f32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub seq_rate: BTreeMap<SequenceId, f32>,
    /// MA3 Load: the cue (number) a sequence is loaded with. A Go, Flash
    /// or Temp that starts the sequence from off starts there; a Go on the
    /// running sequence goes there. Playing the loaded cue uses it up (any
    /// key, like MA3), and so does a Go or Goto; to bump the same cue again,
    /// set the sequence's Restart Mode to Current.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub loaded: BTreeMap<SequenceId, f64>,
    /// Number of the cue each sequence last played (MA3 Restart Mode
    /// Current / Next start from it after Off).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub last_cue: BTreeMap<SequenceId, f64>,
    /// Recent Learn taps per speed master (engine seconds).
    #[serde(skip)]
    pub taps: BTreeMap<SpeedMasterId, Vec<f64>>,
    /// Resolved cues shared with the host's frames (pultd sets this and
    /// invalidates it on every show change); `None` = resolve afresh.
    #[serde(skip)]
    pub render_cache: Option<crate::render::SharedCache>,
    /// Phaser lines that stopped and are still fading out or finishing
    /// their cycle (see [`OnStop`]).
    #[serde(skip)]
    pub ending_phasers: Vec<EndingPhaser>,
    /// Where each phaser's cycle was when its speed last changed:
    /// key ([`phaser_clock_key`]) . A speed change
    /// continues from the current position instead of jumping (MA3). No
    /// entry = the speed never changed: cycles = time × rate.
    #[serde(skip)]
    pub phaser_clocks: BTreeMap<String, ClockMark>,
    /// Engine seconds of the last [`Self::tick`]: when a programmer step
    /// edit needs to know what the stage shows without a time of its own.
    #[serde(skip)]
    pub last_now: f64,
    /// Seconds since the previous output frame (pultd sets it each frame;
    /// 0 = unknown). Phasers use it so a peak or dip that falls between two
    /// frames still goes out: see [`crate::phaser::catch_extreme`].
    #[serde(skip)]
    pub frame_span: f64,
}

/// Where a phaser's cycle was when its speed last changed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockMark {
    /// Engine seconds, and the cycles run by then.
    pub at: f64,
    pub cycles: f64,
    /// The same counted from the line's start (Sync off, NShot). A mark from
    /// before the start is an earlier run's.
    pub since_start: Option<(f64, f64)>,
}

/// A running phaser's speed, for [`EngineState::phaser_rates`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserRate {
    /// Cycles per second.
    pub rate: f64,
    /// Engine seconds when the line started, if known.
    pub start: Option<f64>,
    /// Its sequence is paused since then.
    pub paused_at: Option<f64>,
}

/// A phaser line that has stopped but still shows: fading out or running
/// to the end of its cycle.
#[derive(Debug, Clone, PartialEq)]
pub struct EndingPhaser {
    pub line: CueLine,
    /// Engine seconds when it stopped.
    pub stopped_at: f64,
    /// Intensity level it ran at (sequence master).
    pub level: f32,
    /// Engine seconds when the line started (its cue, or when it was put
    /// into the programmer), so NShot and Sync off carry on where they
    /// were instead of starting over while it ends.
    pub started: Option<f64>,
    /// Sequence it ran in (its speed settings keep applying while it ends).
    pub seq: Option<SequenceId>,
}

/// When the phaser lines of a running cue started, in engine seconds (not
/// scaled by Rate: that is for fades). NShot and Sync off count from it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PhaserStarts {
    /// The Go that started the cue; its lines started then ...
    pub cue: f64,
    /// ... except those tracked in from an earlier cue, which run on: by
    /// clock ([`phaser_line_clock`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tracked: BTreeMap<String, f64>,
}

impl PhaserStarts {
    pub fn of(&self, line: &CueLine, seq: SequenceId) -> f64 {
        phaser_line_clock(line, Some(seq))
            .and_then(|k| self.tracked.get(&k).copied())
            .unwrap_or(self.cue)
    }

    /// Moves everything `d` seconds later (a pause ended).
    fn shift(&mut self, d: f64) {
        self.cue += d;
        self.tracked.values_mut().for_each(|t| *t += d);
    }
}

/// A phaser line another cue took over: it keeps running and lets go of each
/// key while the new value fades in, so the takeover starts from where the
/// phaser is. Held by the sequence that took it, so it doesn't matter if the
/// one it came from goes off meanwhile.
#[derive(Debug, Clone, PartialEq)]
pub struct TakenPhaser {
    pub line: CueLine,
    /// Sequence it ran in: its speed settings and clock keep applying.
    pub seq: SequenceId,
    /// Engine seconds when the line started.
    pub started: f64,
    /// How far that sequence's time was behind (it was paused).
    pub lag: f64,
    /// Share of the master its intensity ran at (an Off fade under way).
    pub level: f32,
    pub keys: BTreeMap<(FixtureId, Attribute), TakenKey>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakenKey {
    /// How strongly it showed when it was taken (0..1).
    pub weight: f32,
    /// (fade, delay) of the value that takes over.
    pub timing: (f32, f32),
}

impl TakenKey {
    /// How strongly it still shows `elapsed` seconds into the cue; `share` =
    /// a crossfade fader is the fade.
    pub fn weight_at(&self, elapsed: f32, share: Option<f32>) -> f32 {
        let done = share.or_else(|| crate::render::progress(elapsed, self.timing));
        self.weight * (1.0 - done.unwrap_or(0.0))
    }
}

/// Where a running phaser line comes from, for [`EngineState::running_phasers`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaserSource {
    Programmer,
    Sequence(SequenceId),
}

/// Sequence and cue number shown by Preview.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PreviewCue {
    pub sequence: SequenceId,
    pub cue: f64,
}

/// One attribute fading after a programmer change (`started_at` lies ahead
/// while its delay runs).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transition {
    pub from: f32,
    pub started_at: f64,
    pub fade: f32,
}

fn first_page() -> u16 {
    1
}

impl Default for EngineState {
    fn default() -> Self {
        EngineState {
            programmer: Programmer::default(),
            playbacks: BTreeMap::new(),
            faders: BTreeMap::new(),
            grand_master: 1.0,
            blackout: false,
            trigger_counter: 0,
            page: 1,
            swap: BTreeSet::new(),
            held_turn: BTreeMap::new(),
            blind: false,
            highlight: false,
            freeze: false,
            preview: None,
            programmer_fade: 0.0,
            transitions: BTreeMap::new(),
            speed_bpm: BTreeMap::new(),
            bpm_source: BTreeMap::new(),
            speed_levels: BTreeMap::new(),
            master_held: BTreeMap::new(),
            seq_speed: BTreeMap::new(),
            seq_rate: BTreeMap::new(),
            loaded: BTreeMap::new(),
            last_cue: BTreeMap::new(),
            taps: BTreeMap::new(),
            render_cache: None,
            ending_phasers: Vec::new(),
            phaser_clocks: BTreeMap::new(),
            last_now: 0.0,
            frame_span: 0.0,
        }
    }
}

/// A running sequence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playback {
    /// Index into the sequence's cue list.
    pub cue: usize,
    /// Cue we are fading from; `None` = fading in from nothing.
    pub from_cue: Option<usize>,
    /// Engine time (seconds) when the current cue was triggered.
    pub started_at: f64,
    /// LTP order: higher = triggered later.
    pub trigger_order: u64,
    /// Engine time the playback was paused at; fades and triggers freeze.
    #[serde(default)]
    pub paused_at: Option<f64>,
    /// Set while the sequence fades out after Off.
    #[serde(default)]
    pub release: Option<Release>,
    /// Flash held: intensity at full regardless of the fader.
    #[serde(default)]
    pub flash: bool,
    /// Started by Flash or a Temp fader; goes off again when that ends.
    #[serde(default)]
    pub temporary: bool,
    /// Rate the cue runs at (1 = normal), from rate masters. Changing it
    /// rebases `started_at`, so the fade continues from where it is.
    #[serde(default = "one")]
    pub rate: f32,
    /// Set while a crossfade fader drives the fade by hand.
    #[serde(default)]
    pub manual: Option<ManualFade>,
    /// What was on stage for this sequence's keys when the cue started: its
    /// own output (mid-fade included) plus, for LTP values new to it, what
    /// other sequences showed. The cue fades from here, so a Go during a
    /// fade or a second sequence never jumps. `None` = fade from the
    /// previous cue's values. Runtime only (tuple keys don't serialise).
    #[serde(skip)]
    pub from_values: Option<BTreeMap<(FixtureId, Attribute), f32>>,
    /// During a manual crossfade: where values this cue releases fade to
    /// (what shows without this sequence). Without one they are held to the
    /// end of the fade. Runtime only.
    #[serde(skip)]
    pub release_to: BTreeMap<(FixtureId, Attribute), f32>,
    /// Per-attribute LTP (MA3): the trigger order at which this sequence
    /// last sent each value. Only values sent before the current cue are
    /// listed (tracked values the last Go did not send again); every other
    /// value was sent at `trigger_order`. Runtime only.
    #[serde(skip)]
    pub key_order: BTreeMap<(FixtureId, Attribute), u64>,
    /// When the phaser lines of `cue` started.
    #[serde(default)]
    pub starts: PhaserStarts,
    /// The same for `from_cue`, whose phasers may still be letting go.
    #[serde(default)]
    pub from_starts: PhaserStarts,
    /// Phasers this cue took over, until its values have arrived. Runtime
    /// only.
    #[serde(skip)]
    pub taken: Vec<TakenPhaser>,
}

fn one() -> f32 {
    1.0
}

/// A fade driven by a crossfade fader: it started at fader position
/// `from_end` (0 or 1, or in between after a cue change by key) and is
/// `progress` (0-1) of the way to the cue.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ManualFade {
    pub from_end: f32,
    pub progress: f32,
}

/// Runtime playback data the JSON state leaves out (its maps have tuple
/// keys): per-attribute LTP orders and fade sources. The autosave carries
/// it, so a restored show looks the same as before the crash.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlaybackRuntime(pub BTreeMap<SequenceId, PlaybackKeys>);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlaybackKeys {
    #[serde(default)]
    pub key_order: Vec<(FixtureId, Attribute, u64)>,
    #[serde(default)]
    pub from_values: Option<Vec<(FixtureId, Attribute, f32)>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub release_to: Vec<(FixtureId, Attribute, f32)>,
}

impl EngineState {
    pub fn playback_runtime(&self) -> PlaybackRuntime {
        PlaybackRuntime(
            self.playbacks
                .iter()
                .map(|(id, p)| {
                    let keys = PlaybackKeys {
                        key_order: p
                            .key_order
                            .iter()
                            .map(|((f, a), o)| (*f, a.clone(), *o))
                            .collect(),
                        from_values: p
                            .from_values
                            .as_ref()
                            .map(|m| m.iter().map(|((f, a), v)| (*f, a.clone(), *v)).collect()),
                        release_to: p
                            .release_to
                            .iter()
                            .map(|((f, a), v)| (*f, a.clone(), *v))
                            .collect(),
                    };
                    (*id, keys)
                })
                .filter(|(_, k)| !k.key_order.is_empty() || k.from_values.is_some())
                .collect(),
        )
    }

    /// Puts back what [`EngineState::playback_runtime`] saved.
    pub fn restore_playback_runtime(&mut self, r: PlaybackRuntime) {
        for (id, k) in r.0 {
            let Some(p) = self.playbacks.get_mut(&id) else {
                continue;
            };
            p.key_order = k
                .key_order
                .into_iter()
                .map(|(f, a, o)| ((f, a), o))
                .collect();
            p.release_to = k
                .release_to
                .into_iter()
                .map(|(f, a, v)| ((f, a), v))
                .collect();
            p.from_values = k
                .from_values
                .map(|v| v.into_iter().map(|(f, a, x)| ((f, a), x)).collect());
        }
    }
}

impl Playback {
    /// LTP order of one of this sequence's values: when it was last sent.
    pub fn order(&self, key: &(FixtureId, Attribute)) -> u64 {
        self.key_order
            .get(key)
            .copied()
            .unwrap_or(self.trigger_order)
    }

    /// The time this playback's fades see: frozen while paused.
    pub fn time(&self, now: f64) -> f64 {
        self.paused_at.unwrap_or(now)
    }

    /// Remaining output level while releasing (1.0 when not releasing).
    /// Seconds into the current cue's timing, after rate masters; a manual
    /// crossfade maps its progress onto the cue's whole duration.
    pub fn cue_elapsed(&self, show: &Show, cue: Option<&Cue>, now: f64) -> f32 {
        match (self.manual, cue) {
            (Some(m), Some(c)) => {
                let d = cue_duration(show, c) as f32;
                if m.progress >= 1.0 {
                    f32::MAX
                } else {
                    m.progress * d
                }
            }
            _ => ((self.time(now) - self.started_at).max(0.0) * self.rate as f64) as f32,
        }
    }

    /// A crossfade fader on a cue with no time at all (fade and delay 0):
    /// the fader itself is the fade, so every value and phaser line moves
    /// by its position (MA3 X-Fade). `None` otherwise.
    pub fn manual_share(&self, show: &Show, cue: &Cue) -> Option<f32> {
        let m = self.manual?;
        (cue_duration(show, cue) <= 0.0).then(|| m.progress.clamp(0.0, 1.0))
    }

    pub fn release_level(&self, now: f64) -> f32 {
        match self.release {
            None => 1.0,
            Some(r) if r.fade <= 0.0 => 0.0,
            Some(r) => (1.0 - ((self.time(now) - r.started_at) as f32 / r.fade)).clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub started_at: f64,
    pub fade: f32,
}

/// The operator's working area. It is shaped like a cue so that Store can
/// turn it into one without losing recipe information.
///
/// Values come in two layers, as in MA3: *active* values (what Store and
/// Update take) and *inactive* ones (still output, but no longer stored).
/// The second Clear moves active values to inactive; the third removes all.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Programmer {
    /// Selected fixtures in selection order (the flattened `sources`).
    pub selection: Vec<FixtureId>,
    /// Set when the selection is exactly one group, for UIs that show it.
    pub selection_group: Option<GroupId>,
    /// How the selection was built: groups stay groups, so presets applied
    /// to them become recipes (group + preset) that follow later group edits.
    #[serde(default)]
    pub sources: Vec<SelectionSource>,
    /// Next/Prev stepping: only this MAtricks step of `selection` is
    /// active (one fixture when MAtricks are off).
    #[serde(default)]
    pub step: Option<usize>,
    /// MAtricks and Align on the selection.
    #[serde(default)]
    pub matricks: Matricks,
    /// The attribute Align is working on: the first one turned since Align
    /// was switched on. Turning another one switches Align off (MA3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align_on: Option<Attribute>,
    /// Selection grid cells set by hand (Selection grid window, From
    /// layout); fixtures not in it go in a new row. Empty = one row.
    #[serde(default)]
    pub grid: Vec<GridCell>,
    /// MA3 grid cursor: the selection-grid cell the next selected fixture
    /// goes to. Moves after each selection by `cursor_mode`.
    #[serde(default)]
    pub cursor: GridPos,
    /// MA3 grid area (`Grid 0/1 Thru 3/2`): the far corner from `cursor`.
    /// The next selection fills the area row by row, then it is used up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor_to: Option<GridPos>,
    /// MA3 Move Grid Cursor. Kept by Clear (it is a working preference).
    #[serde(default)]
    pub cursor_mode: GridCursor,
    /// Selections that `Down` went down from (sources, grid, cursor); `Up`
    /// goes back to the last one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub up: Vec<(Vec<SelectionSource>, Vec<GridCell>, GridPos)>,
    /// Preset and phaser applications (recipe lines), in order.
    pub lines: Vec<CueLine>,
    /// Values set by hand; these sit on top of `lines`. A line called
    /// later takes its keys out of here (last call wins).
    pub values: BTreeMap<FixtureId, BTreeMap<Attribute, f32>>,
    #[serde(default)]
    pub inactive_lines: Vec<CueLine>,
    #[serde(default)]
    pub inactive_values: BTreeMap<FixtureId, BTreeMap<Attribute, f32>>,
    /// Individual fade / delay per fixture (MA3's Fade and Delay encoder
    /// layers). Phasers applied in the programmer ripple in by them, and
    /// Store writes them into the cue's lines.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub timing: BTreeMap<FixtureId, crate::model::FixtureTiming>,
    /// When each phaser was last applied (engine seconds), for the ripple-in.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub phaser_started: BTreeMap<String, f64>,
    /// A value was given since the last selection: the next selection
    /// starts a new one instead of adding (MA3).
    #[serde(default)]
    pub fresh: bool,
    /// MA3 programmer step the encoders and presets write to, from 0
    /// (step 1). A value in step 2 or later makes that attribute a
    /// phaser; one past the last step is a new, empty step ("3 / 2").
    #[serde(default)]
    pub phaser_step: usize,
    /// MA3 All steps (the step bar's "*"): values go into every step.
    #[serde(default)]
    pub all_steps: bool,
    /// MA3 Sync off (encoder bar): phasers made or recalled in the
    /// programmer start at step 1 instead of joining the shared clock.
    #[serde(default)]
    pub sync_off: bool,
    /// MA3 Single Step (encoder bar): programmer phasers stand still on
    /// the step the step bar shows, so each step can be set on its own.
    #[serde(default)]
    pub single_step: bool,
    /// Encoder bar feature group (its name), shared by every screen like
    /// MA3's user profile: dynamic preset pools on all screens follow it.
    /// Kept by Clear (a working preference).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    /// Preset pool the dynamic preset pools show (a preset kind); follows
    /// `feature`, and a pool's kind buttons can pick another one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset_pool: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionSource {
    Group(GroupId),
    Fixture(FixtureId),
}

/// How a selection command combines with the current selection.
/// A fixture's place in the selection grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridCell {
    pub fixture: FixtureId,
    pub x: i32,
    pub y: i32,
    /// MA3 3D selection grid; 0 for a flat grid.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub z: i32,
}

impl GridCell {
    fn at(fixture: FixtureId, p: GridPos) -> GridCell {
        GridCell {
            fixture,
            x: p.x,
            y: p.y,
            z: p.z,
        }
    }

    pub fn pos(&self) -> GridPos {
        GridPos::new(self.x, self.y, self.z)
    }
}

fn is_zero(v: &i32) -> bool {
    *v == 0
}

/// MA3 Move Grid Cursor: where the grid cursor goes after a selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GridCursor {
    /// Next free cell to the right on the same row.
    #[default]
    AppendX,
    /// X 0 on the row below everything selected.
    NewLine,
    /// Stays where it is.
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SelectMode {
    #[default]
    Replace,
    Add,
    Remove,
    Toggle,
}

impl Programmer {
    /// A new selection starts: empty grid, cursor home.
    fn start_grid(&mut self) {
        self.selection.clear();
        // An area waits for the next selection; any other new grid starts
        // at 0 / 0.
        self.grid.clear();
        if self.cursor_to.is_none() {
            self.cursor = GridPos::default();
        }
    }

    /// After the grid was set by hand, the cursor goes where the next
    /// fixture would follow it (Append X: after the last row, New Line:
    /// below it).
    fn cursor_after_grid(&mut self) {
        self.cursor_to = None;
        let cells = self.grid_cells();
        // It stays on its layer while that has fixtures.
        let z = match cells.iter().map(|c| c.2).max() {
            None => {
                self.cursor = GridPos::default();
                return;
            }
            Some(_) if cells.iter().any(|c| c.2 == self.cursor.z) => self.cursor.z,
            Some(top) => top,
        };
        let layer = || cells.iter().filter(|c| c.2 == z);
        let last = layer().map(|c| c.1).max().unwrap_or(0);
        match self.cursor_mode {
            GridCursor::AppendX => {
                let x = layer().filter(|c| c.1 == last).map(|c| c.0).max();
                self.cursor = GridPos::new(x.unwrap_or(-1) + 1, last, z);
            }
            GridCursor::NewLine => self.cursor = GridPos::new(0, last + 1, z),
            GridCursor::None => {}
        }
    }

    /// No active values (what Store would take).
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.values.is_empty()
    }

    /// Nothing at all, active or inactive.
    pub fn is_clear(&self) -> bool {
        self.is_empty() && self.inactive_lines.is_empty() && self.inactive_values.is_empty()
    }

    /// Selection-grid cell of every selected fixture, in selection order.
    /// Fixtures without a cell set go in a new row below the set ones.
    pub fn grid_cells(&self) -> Vec<(i32, i32, i32)> {
        if self.grid.is_empty() {
            return (0..self.selection.len())
                .map(|k| (k as i32, 0, 0))
                .collect();
        }
        let row = self.grid.iter().map(|c| c.y).max().unwrap_or(0) + 1;
        let mut x = 0;
        self.selection
            .iter()
            .map(|f| match self.grid.iter().find(|c| c.fixture == *f) {
                Some(c) => (c.x, c.y, c.z),
                None => {
                    x += 1;
                    (x - 1, row, 0)
                }
            })
            .collect()
    }

    /// Where MAtricks put every selected fixture (selection order).
    pub fn places(&self) -> Vec<[crate::matricks::Place; 3]> {
        self.matricks.places(&self.grid_cells())
    }

    /// MAtricks X unit of every selected fixture (selection order).
    fn units(&self) -> Vec<usize> {
        self.places().iter().map(|p| p[0].unit).collect()
    }

    /// Next/Prev steps the selection has.
    pub fn step_count(&self) -> usize {
        self.matricks.steps_of(&self.units())
    }

    /// The fixtures commands act on: the current Next/Prev step (and the
    /// MAtricks Y / Z steps), else the whole selection. In MAtricks order.
    pub fn active_selection(&self) -> Vec<FixtureId> {
        self.matricks
            .active_of(&self.places(), self.step)
            .into_iter()
            .map(|i| self.selection[i])
            .collect()
    }

    /// MAtricks layers (Fade, Delay, Speed, Phase) of every selected
    /// fixture that one of them reaches. Empty while no layer is set.
    pub fn layer_values(&self) -> BTreeMap<FixtureId, crate::matricks::LayerValues> {
        use crate::matricks::Layer;
        let m = &self.matricks;
        if !m.has_layers() {
            return BTreeMap::new();
        }
        self.selection
            .iter()
            .zip(self.places())
            .map(|(f, p)| {
                (
                    *f,
                    crate::matricks::LayerValues {
                        fade: m.layer(&p, Layer::Fade),
                        delay: m.layer(&p, Layer::Delay),
                        speed: m.layer(&p, Layer::Speed),
                        phase: m.layer(&p, Layer::Phase),
                    },
                )
            })
            .collect()
    }

    /// The fixture's fade / delay: its own (Fade / Delay encoder layers),
    /// else the MAtricks layers.
    pub fn timing_with_layers(&self) -> BTreeMap<FixtureId, crate::model::FixtureTiming> {
        let mut out = self.timing.clone();
        for (f, l) in self.layer_values() {
            if l.fade.is_none() && l.delay.is_none() {
                continue;
            }
            let e = out.entry(f).or_default();
            if e.fade.is_none() {
                e.fade = l.fade.map(|v| v.max(0.0));
            }
            if e.delay.is_none() {
                e.delay = l.delay.map(|v| v.max(0.0));
            }
        }
        out
    }

    /// The programmer's lines with the MAtricks Phase and Speed layers put
    /// on its phaser lines (they win over a line's own phase / speed, e.g.
    /// the phases a recalled phaser preset brings). Borrowed when none is set.
    pub fn lines_with_layers(&self, show: &Show) -> std::borrow::Cow<'_, [CueLine]> {
        let layers = self.layer_values();
        if !layers
            .values()
            .any(|l| l.phase.is_some() || l.speed.is_some())
        {
            return std::borrow::Cow::Borrowed(&self.lines);
        }
        let mut lines = self.lines.clone();
        for l in &mut lines {
            if l.phaser(show).is_none() {
                continue;
            }
            for f in show.line_targets(l) {
                let Some(v) = layers.get(&f).or_else(|| layers.get(&f.main())) else {
                    continue;
                };
                // The MAtricks layer wins over the line's own phase / speed
                // (a recalled phaser preset brings its stored phases).
                if let Some(ph) = v.phase {
                    l.phase.insert(f, ph.rem_euclid(360.0));
                }
                if let Some(sp) = v.speed {
                    l.speed.insert(f, sp.max(0.0));
                }
            }
        }
        std::borrow::Cow::Owned(lines)
    }

    /// Next free id for a phaser of the programmer's own.
    pub fn next_phaser_id(&self) -> PhaserId {
        self.lines
            .iter()
            .chain(&self.inactive_lines)
            .filter_map(|l| match &l.content {
                LineContent::Phaser(p) => Some(p.id),
                _ => None,
            })
            .max()
            .unwrap_or(0)
            + 1
    }

    /// Phase spread slot of every selected fixture from MAtricks and the
    /// selection grid, for phaser lines. Empty while both are untouched, so
    /// the phaser's own Blocks and Wings apply.
    pub fn phaser_slots(&self) -> BTreeMap<FixtureId, (u32, u32)> {
        if self.matricks.is_off() && self.grid.is_empty() {
            return BTreeMap::new();
        }
        let slots = self.matricks.slots_of(&self.units());
        self.selection
            .iter()
            .zip(slots)
            .map(|(f, (i, n))| (*f, (i as u32, n as u32)))
            .collect()
    }

    /// Fan position 0..1 of each active fixture (MAtricks Blocks, Groups,
    /// Wings over the selection grid), in active-selection order.
    pub fn fan_positions(&self) -> Vec<(FixtureId, f32)> {
        let places = self.places();
        let units: Vec<usize> = places.iter().map(|p| p[0].unit).collect();
        let idx = self.matricks.active_of(&places, self.step);
        let pos = self
            .matricks
            .positions_of(&idx.iter().map(|&i| units[i]).collect::<Vec<_>>());
        idx.into_iter()
            .map(|i| self.selection[i])
            .zip(pos)
            .collect()
    }

    /// Targets for recipe lines: each selected group as a group, loose
    /// fixtures together. While stepping, just the one fixture.
    pub(crate) fn targets(&self) -> Vec<Target> {
        if self.step.is_some() {
            return vec![Target::Fixtures(self.active_selection())];
        }
        let mut out = Vec::new();
        let mut loose = Vec::new();
        for s in &self.sources {
            match s {
                SelectionSource::Group(g) => out.push(Target::Group(*g)),
                SelectionSource::Fixture(f) => loose.push(*f),
            }
        }
        if !loose.is_empty() {
            out.push(Target::Fixtures(loose));
        }
        out
    }
}

/// How [`EngineState::phaser_phase`] changes per-fixture phases.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaseOp {
    /// MA3 "360": 0..360 evenly across the selection.
    Even,
    /// `Phase from Thru to` by MAtricks position.
    Spread { from: f32, to: f32 },
    /// Back to the phaser's own spread.
    Reset,
    /// Mirror: each phase becomes 360 - phase.
    Invert,
    /// Encoder: add degrees.
    Nudge(f32),
    /// Encoder on the Phase layer: each fixture moves by the degrees times
    /// its place in the selection (0 for the first, stopping short of the
    /// last so 360 ends one step before the first comes round), or by its
    /// Align weight when Align is on. Turning it from 0 makes a chase.
    Fan(f32),
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum StateError {
    #[error("unknown {0} {1}")]
    Unknown(&'static str, u32),
    #[error("sequence {0} has no cues")]
    EmptySequence(SequenceId),
    #[error("executor {0} is not assigned to a sequence")]
    NotASequence(ExecutorId),
    #[error("nothing selected")]
    NoSelection,
    #[error("nothing to update: no running cue or preset holds these values")]
    NothingToUpdate,
    #[error("unknown preset {0}")]
    UnknownPreset(String),
    #[error("programmer is empty")]
    EmptyProgrammer,
    #[error("nothing removed: preset {0} holds none of the programmer's active attributes for these fixtures")]
    NothingToRemove(String),
    #[error("preset {0} holds no values for the selected fixtures")]
    PresetNotForSelection(String),
    #[error("nothing stored: the {} pool only takes {} values (the programmer holds {})", .0.label(), .0.label(), crate::attribute::PresetKind::list(.1))]
    NothingFits(
        crate::attribute::PresetKind,
        Vec<crate::attribute::PresetKind>,
    ),
    #[error("no selected fixture has cells (sub-fixtures)")]
    NoCells,
    #[error("select all cells of a fixture first (Down), then arrange them")]
    NoCellGrid,
    #[error("already at the top (no Down to go back from)")]
    NotDown,
    #[error("cue {0} already exists; store with overwrite or merge")]
    CueExists(f64),
    #[error("nothing on page {0} slot {1}")]
    EmptySlot(u16, u16),
    #[error("preset {0} already exists; store with merge or overwrite")]
    PresetExists(String),
    #[error("no cue {0} to {1}")]
    NoCue(f64, &'static str),
    #[error("no programmer phaser moves {0} on the selection (set a value in step 2 first)")]
    NoPhaser(String),
    #[error("{0}")]
    Invalid(String),
}

impl EngineState {
    // ---- masters -------------------------------------------------------

    pub fn set_grand_master(&mut self, v: f32) {
        self.grand_master = clamp01(v);
    }

    /// Moves an executor fader. Sequence masters start their sequence when
    /// leaving 0 (auto start) and turn it off at 0 (auto stop), like MA3;
    /// Temp faders always do both, and in between drive the fade by hand.
    /// The hand left the executor's fader (touch fader lifted, motor
    /// fader touch released): it goes where its On release setting says.
    /// `double_tap`: the second of two quick taps that did not move it.
    /// True if it moved.
    pub fn release_fader(
        &mut self,
        show: &Show,
        exec: ExecutorId,
        double_tap: bool,
        now: f64,
    ) -> Result<bool, StateError> {
        let e = show
            .executor(exec)
            .ok_or(StateError::Unknown("executor", exec))?;
        let Some(v) = e.release.level(double_tap) else {
            return Ok(false);
        };
        self.set_fader(show, exec, v, now)?;
        Ok(true)
    }

    pub fn set_fader(
        &mut self,
        show: &Show,
        exec: ExecutorId,
        v: f32,
        now: f64,
    ) -> Result<(), StateError> {
        let e = show
            .executor(exec)
            .ok_or(StateError::Unknown("executor", exec))?;
        // Controllers often stop a step short of the ends (the F1's knobs
        // bottom out at 1/4096): that last step counts as the end, or an
        // X-Fade never completes its cue and auto start/stop never fire.
        let v = match clamp01(v) {
            v if v <= FADER_END => 0.0,
            v if v >= 1.0 - FADER_END => 1.0,
            v => v,
        };
        let old = self.fader(exec);
        self.faders.insert(exec, v);
        // MA3: the master level belongs to the sequence, so every executor
        // that is a handle to the same sequence's master (on other pages)
        // shows and keeps the same level; a page change never jumps it.
        // A Temp fader is no master (its position is the fade).
        if let Assignment::Sequence(seq) = e.assignment {
            if e.fader == FaderFunction::Master {
                for o in &show.executors {
                    if o.id != exec
                        && o.assignment == Assignment::Sequence(seq)
                        && o.fader == FaderFunction::Master
                    {
                        self.faders.insert(o.id, v);
                    }
                }
            }
        }
        // A speed master's level belongs to the master: every executor it
        // is assigned to shows the same level.
        if let Assignment::SpeedMaster(m) = e.assignment {
            self.speed_levels.insert(m, v);
            for o in &show.executors {
                if o.assignment == Assignment::SpeedMaster(m) {
                    self.faders.insert(o.id, v);
                }
            }
        }
        // The rate master likewise (a spread rate master: every fader of it
        // is the same level).
        if e.assignment == Assignment::RateMaster {
            for o in &show.executors {
                if o.assignment == Assignment::RateMaster {
                    self.faders.insert(o.id, v);
                }
            }
        }
        match e.assignment {
            Assignment::GrandMaster => self.grand_master = v,
            Assignment::RateMaster | Assignment::SpeedMaster(_) => self.apply_rates(show, now),
            Assignment::Sequence(_) if e.fader == FaderFunction::Rate => {
                self.apply_rates(show, now)
            }
            // Individual phaser speed: render reads the fader.
            Assignment::Sequence(_) if e.fader == FaderFunction::Speed => {}
            Assignment::Sequence(seq) if e.fader == FaderFunction::Crossfade => {
                self.crossfade(show, seq, old, v, now)?
            }
            Assignment::Sequence(seq) => {
                let Some(s) = show.sequence(seq) else {
                    return Ok(());
                };
                let temp = e.fader == FaderFunction::Temp;
                let running = self
                    .playbacks
                    .get(&seq)
                    .is_some_and(|p| p.release.is_none());
                if old <= 0.0 && v > 0.0 && !running && (temp || s.auto_start) && !s.cues.is_empty()
                {
                    let first = self.start_index(s);
                    self.start_cue(show, seq, None, first, now);
                    if temp {
                        self.playbacks.get_mut(&seq).unwrap().temporary = true;
                    }
                } else if v <= 0.0 && old > 0.0 && running && (temp || s.auto_stop) {
                    let flashing = self.playbacks.get(&seq).is_some_and(|p| p.flash);
                    if !flashing {
                        self.off(show, seq, now);
                    }
                }
                if temp && v > 0.0 {
                    self.temp_fade(show, seq, v, now);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// MA3 Temp fader: a manual timeline from off into the cue it started.
    /// The fader position is how far the cue's fade has run (colour and
    /// position move with it, not just intensity); at the top the cue is
    /// complete, down again runs it back.
    fn temp_fade(&mut self, show: &Show, seq: SequenceId, v: f32, now: f64) {
        let Some(s) = show.sequence(seq) else { return };
        let Some(p) = self
            .playbacks
            .get_mut(&seq)
            .filter(|p| p.temporary && p.release.is_none() && !p.flash)
        else {
            return;
        };
        if v < 1.0 {
            p.manual = Some(ManualFade {
                from_end: 0.0,
                progress: v,
            });
        } else if p.manual.take().is_some() {
            let d = s
                .cues
                .get(p.cue)
                .map(|c| cue_duration(show, c))
                .unwrap_or(0.0);
            p.started_at = p.time(now) - d / p.rate.max(MIN_RATE) as f64;
        }
    }

    /// Manual crossfade (MA3 X-Fade). Leaving either end of the fader runs
    /// a Go whose fade follows the fader; reaching the other end completes
    /// it. When a key changed the cue with the fader in between, the next
    /// move starts a new crossfade from there, over the travel that is left.
    fn crossfade(
        &mut self,
        show: &Show,
        seq: SequenceId,
        old: f32,
        v: f32,
        now: f64,
    ) -> Result<(), StateError> {
        let manual = self
            .playbacks
            .get(&seq)
            .filter(|p| p.release.is_none())
            .and_then(|p| p.manual);
        let from_end = match manual {
            Some(m) => m.from_end,
            None if old != v => old,
            None => return Ok(()),
        };
        if manual.is_none() {
            self.go(show, seq, now)?;
            let (from, to) = crate::render::crossfade_ends(show, self, seq, now);
            let p = self.playbacks.get_mut(&seq).expect("running after go");
            p.from_values.get_or_insert_default().extend(from);
            p.release_to = to;
        }
        let progress = if v >= from_end {
            (v - from_end) / (1.0 - from_end).max(f32::EPSILON)
        } else {
            (from_end - v) / from_end
        };
        let Some(s) = show.sequence(seq) else {
            return Ok(());
        };
        let p = self.playbacks.get_mut(&seq).expect("running after go");
        if progress >= 1.0 {
            // Done: hand back to the clock with the fade complete.
            p.manual = None;
            let d = s
                .cues
                .get(p.cue)
                .map(|c| cue_duration(show, c))
                .unwrap_or(0.0);
            p.started_at = p.time(now) - d / p.rate.max(MIN_RATE) as f64;
            if d <= 0.0 {
                // The fader already faded the old cue's phasers out; a
                // timeless cue would otherwise stop them again by their
                // own stop fade.
                p.from_cue = None;
            }
        } else {
            p.manual = Some(ManualFade { from_end, progress });
        }
        Ok(())
    }

    /// After [`Show::migrate_speed_masters`]: BPMs and fader levels kept
    /// per old speed master executor move to its new number.
    pub fn follow_speed_masters(&mut self, map: &BTreeMap<ExecutorId, SpeedMasterId>) {
        let old = std::mem::take(&mut self.speed_bpm);
        for (exec, bpm) in old {
            if let Some(m) = map.get(&exec) {
                self.speed_bpm.insert(*m, bpm);
            }
        }
        for (exec, m) in map {
            if let Some(v) = self.faders.get(exec) {
                self.speed_levels.entry(*m).or_insert(*v);
            }
        }
    }

    /// Fader level of a speed master (0..1, 0.5 = normal speed).
    pub fn speed_level(&self, m: SpeedMasterId) -> f32 {
        self.speed_levels.get(&m).copied().unwrap_or(0.5)
    }

    /// Speed master as a multiplier: fader (50% = 1) times its BPM over
    /// 60 when one was learned or set (MA3: 60 BPM = normal).
    pub fn speed_factor(&self, m: SpeedMasterId) -> f32 {
        let bpm = self.speed_bpm.get(&m).map(|b| b / 60.0).unwrap_or(1.0);
        self.speed_level(m) * 2.0 * bpm
    }

    /// MA3 individual speed of a sequence: its executor's Speed fader
    /// (50% = 1, 100% = 2; none = 1).
    pub fn sequence_speed(&self, show: &Show, seq: SequenceId) -> f32 {
        let fader = show
            .executors
            .iter()
            .find(|e| e.assignment == Assignment::Sequence(seq) && e.fader == FaderFunction::Speed)
            .map(|e| self.faders.get(&e.id).map(|v| v * 2.0).unwrap_or(1.0))
            .unwrap_or(1.0);
        fader * self.knob(KnobFunction::Speed, seq) * 2.0
    }

    /// A sequence's Speed or Rate knob, 0..1 (0.5 = normal).
    pub fn knob(&self, f: KnobFunction, seq: SequenceId) -> f32 {
        let m = match f {
            KnobFunction::Speed => &self.seq_speed,
            KnobFunction::Rate => &self.seq_rate,
        };
        m.get(&seq).copied().unwrap_or(0.5)
    }

    /// Sets a sequence's Speed or Rate knob (0..1, 0.5 = normal).
    pub fn set_knob(&mut self, show: &Show, f: KnobFunction, seq: SequenceId, v: f32, now: f64) {
        let v = if v.is_finite() { clamp01(v) } else { 0.5 };
        let m = match f {
            KnobFunction::Speed => &mut self.seq_speed,
            KnobFunction::Rate => &mut self.seq_rate,
        };
        if (v - 0.5).abs() < 1e-4 {
            m.remove(&seq);
        } else {
            m.insert(seq, v);
        }
        self.apply_rates(show, now);
    }

    /// Rate (1 = normal) for a sequence: the global rate master times the
    /// sequence's own Rate fader and its Rate Master setting (a speed
    /// master). Faders: 50% = 1, 100% = 2.
    pub fn sequence_rate(&self, show: &Show, seq: SequenceId) -> f32 {
        let level = |id: ExecutorId| self.faders.get(&id).map(|v| v * 2.0).unwrap_or(1.0);
        let global = show
            .executors
            .iter()
            .find(|e| e.assignment == Assignment::RateMaster)
            .map(|e| level(e.id))
            .unwrap_or(1.0);
        let own = show
            .executors
            .iter()
            .find(|e| e.assignment == Assignment::Sequence(seq) && e.fader == FaderFunction::Rate)
            .map(|e| level(e.id))
            .unwrap_or(1.0);
        let master = show
            .sequence(seq)
            .and_then(|s| s.rate_master)
            .map(|m| self.speed_factor(m))
            .unwrap_or(1.0);
        (global * own * master * self.knob(KnobFunction::Rate, seq) * 2.0).max(MIN_RATE)
    }

    /// Brings every playback's rate up to date, keeping fades continuous.
    pub fn apply_rates(&mut self, show: &Show, now: f64) {
        let rates: Vec<(SequenceId, f32)> = self
            .playbacks
            .keys()
            .map(|id| (*id, self.sequence_rate(show, *id)))
            .collect();
        for (id, r) in rates {
            let p = self.playbacks.get_mut(&id).expect("listed");
            if (p.rate - r).abs() > 1e-6 {
                let t = p.time(now);
                p.started_at = t - (t - p.started_at) * p.rate as f64 / r as f64;
                p.rate = r;
            }
        }
    }

    /// Keys on master executors (MA3): speed master Learn / HalfSpeed /
    /// DoubleSpeed; rate master HalfSpeed / DoubleSpeed; grand and group
    /// masters Flash (full while held) and Black (0 while held).
    fn master_key(
        &mut self,
        show: &Show,
        exec: ExecutorId,
        func: KeyFunction,
        pressed: bool,
        now: f64,
    ) -> Result<(), StateError> {
        let e = show
            .executor(exec)
            .ok_or(StateError::Unknown("executor", exec))?;
        match (e.assignment.clone(), func, pressed) {
            (Assignment::SpeedMaster(m), KeyFunction::Learn, true) => self.tap(show, m, now),
            (
                Assignment::SpeedMaster(m),
                KeyFunction::HalfSpeed | KeyFunction::DoubleSpeed,
                true,
            ) => {
                let f = if func == KeyFunction::HalfSpeed {
                    0.5
                } else {
                    2.0
                };
                let bpm = self.speed_bpm.get(&m).copied().unwrap_or(60.0) * f;
                self.speed_bpm.insert(m, bpm.clamp(1.0, 600.0));
                self.bpm_source.remove(&m);
                self.apply_rates(show, now);
            }
            (Assignment::SpeedMaster(m), KeyFunction::Link, true) => {
                let src = match self.bpm_source(m) {
                    BpmSource::Link => BpmSource::Manual,
                    BpmSource::Manual => BpmSource::Link,
                };
                self.set_bpm_source(m, src);
            }
            (Assignment::SpeedMaster(m), KeyFunction::Speed1 | KeyFunction::Rate1, true) => {
                self.speed1(show, m, now)
            }
            (Assignment::SpeedMaster(m), KeyFunction::SpeedX1, true) => {
                self.set_speed_level(show, m, 0.5, now)
            }
            (Assignment::RateMaster, KeyFunction::Rate1, true) => {
                self.set_fader(show, exec, 0.5, now)?
            }
            (Assignment::RateMaster, KeyFunction::HalfSpeed | KeyFunction::DoubleSpeed, true) => {
                let f = if func == KeyFunction::HalfSpeed {
                    0.5
                } else {
                    2.0
                };
                let v = self.fader(exec);
                self.set_fader(show, exec, (v * f).clamp(0.0, 1.0), now)?;
            }
            (
                Assignment::GrandMaster | Assignment::GroupMaster(_),
                KeyFunction::Flash | KeyFunction::Black,
                _,
            ) => {
                if pressed {
                    let v = self.fader(exec);
                    self.master_held.entry(exec).or_insert(v);
                    let to = if func == KeyFunction::Flash { 1.0 } else { 0.0 };
                    self.set_fader(show, exec, to, now)?;
                } else if let Some(v) = self.master_held.remove(&exec) {
                    self.set_fader(show, exec, v, now)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Sets a speed master's fader level (0..1, 0.5 = normal) on every
    /// executor it is assigned to, or without one.
    pub fn set_speed_level(&mut self, show: &Show, m: SpeedMasterId, v: f32, now: f64) {
        let v = if v.is_finite() { clamp01(v) } else { 0.5 };
        self.speed_levels.insert(m, v);
        for e in &show.executors {
            if e.assignment == Assignment::SpeedMaster(m) {
                self.faders.insert(e.id, v);
            }
        }
        self.apply_rates(show, now);
    }

    /// MA3 Speed1: the speed master back to its base speed, 60 BPM with
    /// the fader in the middle.
    pub fn speed1(&mut self, show: &Show, m: SpeedMasterId, now: f64) {
        self.speed_bpm.insert(m, 60.0);
        self.bpm_source.remove(&m);
        self.set_speed_level(show, m, 0.5, now);
    }

    /// Speed masters on Link take the session tempo (`None`: no session,
    /// they keep their last BPM). True if a BPM changed.
    pub fn follow_link(&mut self, show: &Show, tempo: Option<f32>, now: f64) -> bool {
        let Some(t) = tempo.filter(|t| t.is_finite() && *t > 0.0) else {
            return false;
        };
        let t = t.clamp(1.0, 600.0);
        let mut changed = false;
        for (&m, src) in &self.bpm_source {
            if *src == BpmSource::Link
                && self.speed_bpm.get(&m).is_none_or(|b| (b - t).abs() > 0.001)
            {
                self.speed_bpm.insert(m, t);
                changed = true;
            }
        }
        if changed {
            self.apply_rates(show, now);
        }
        changed
    }

    /// Sets where a speed master's BPM comes from.
    pub fn set_bpm_source(&mut self, m: SpeedMasterId, src: BpmSource) {
        match src {
            BpmSource::Manual => self.bpm_source.remove(&m),
            s => self.bpm_source.insert(m, s),
        };
    }

    pub fn bpm_source(&self, m: SpeedMasterId) -> BpmSource {
        self.bpm_source.get(&m).copied().unwrap_or_default()
    }

    /// MA3 Speed1 / Rate1 on an executor. Speed master: 60 BPM, fader in
    /// the middle (both). Rate master (Rate1): fader in the middle.
    /// Sequence: Speed1 resets its own Speed fader and knob, Rate1 its
    /// own Rate fader and knob; speed masters it follows stay as they are.
    pub fn executor_reset_speed(
        &mut self,
        show: &Show,
        exec: ExecutorId,
        rate: bool,
        now: f64,
    ) -> Result<(), StateError> {
        let e = show
            .executor(exec)
            .ok_or(StateError::Unknown("executor", exec))?;
        match e.assignment {
            Assignment::SpeedMaster(m) => self.speed1(show, m, now),
            Assignment::RateMaster if rate => self.set_fader(show, exec, 0.5, now)?,
            Assignment::Sequence(seq) => {
                // MA3: only the sequence's own speed / rate; a speed master
                // it follows is left alone (Moriz tested on MA3).
                let (fader, knob) = if rate {
                    (FaderFunction::Rate, KnobFunction::Rate)
                } else {
                    (FaderFunction::Speed, KnobFunction::Speed)
                };
                let own: Vec<ExecutorId> = show
                    .executors
                    .iter()
                    .filter(|o| o.assignment == Assignment::Sequence(seq) && o.fader == fader)
                    .map(|o| o.id)
                    .collect();
                for id in own {
                    self.set_fader(show, id, 0.5, now)?;
                }
                self.set_knob(show, knob, seq, 0.5, now);
            }
            _ => {}
        }
        Ok(())
    }

    /// Learn on a speed master: the BPM follows the last few taps.
    pub fn tap(&mut self, show: &Show, master: SpeedMasterId, now: f64) {
        self.bpm_source.remove(&master);
        let taps = self.taps.entry(master).or_default();
        if taps.last().is_some_and(|t| now - t > 2.0 || now <= *t) {
            taps.clear();
        }
        taps.push(now);
        if taps.len() > 5 {
            taps.remove(0);
        }
        if taps.len() >= 2 {
            let span = taps[taps.len() - 1] - taps[0];
            let bpm = 60.0 * (taps.len() - 1) as f64 / span;
            self.speed_bpm.insert(master, bpm.clamp(1.0, 600.0) as f32);
            self.apply_rates(show, now);
        }
    }

    /// Fader level for an executor; unset faders are at full.
    pub fn fader(&self, exec: ExecutorId) -> f32 {
        self.faders.get(&exec).copied().unwrap_or(1.0)
    }

    // ---- playback ------------------------------------------------------

    pub fn go(&mut self, show: &Show, seq: SequenceId, now: f64) -> Result<(), StateError> {
        let s = show
            .sequence(seq)
            .ok_or(StateError::Unknown("sequence", seq))?;
        if s.cues.is_empty() {
            return Err(StateError::EmptySequence(seq));
        }
        // A loaded cue is the next cue, and a Go uses it up (MA3 Load).
        // (Already on it, e.g. a held bump that loaded it: on to the next.)
        let current = self
            .playbacks
            .get(&seq)
            .filter(|p| p.release.is_none())
            .map(|p| p.cue);
        let loaded = self.loaded_cue(s).filter(|&i| Some(i) != current);
        let restart = self.start_index(s);
        self.loaded.remove(&seq);
        // A sequence fading out after Off starts again (Restart Mode).
        let (from, next) = match self.playbacks.get(&seq).filter(|p| p.release.is_none()) {
            None => (None, restart),
            Some(p) if loaded.is_some() => (Some(p.cue), loaded.unwrap()),
            Some(p) if p.cue + 1 < s.cues.len() => (Some(p.cue), p.cue + 1),
            Some(p) if s.wrap => (Some(p.cue), 0),
            Some(p) => (Some(p.cue), p.cue),
        };
        self.start_cue(show, seq, from, next, now);
        Ok(())
    }

    /// Index of the cue sequence `s` is loaded with, if it still exists.
    pub fn loaded_cue(&self, s: &Sequence) -> Option<usize> {
        let n = self.loaded.get(&s.id)?;
        s.cues.iter().position(|c| (c.number - n).abs() < 1e-4)
    }

    /// Where a sequence starts when it is turned on from off: the loaded
    /// cue, else what its Restart Mode says (first cue by default).
    pub fn start_index(&self, s: &Sequence) -> usize {
        if let Some(i) = self.loaded_cue(s) {
            return i;
        }
        let last = self
            .last_cue
            .get(&s.id)
            .and_then(|n| s.cues.iter().position(|c| (c.number - n).abs() < 1e-4));
        match (s.restart, last) {
            (RestartMode::Current, Some(i)) => i,
            (RestartMode::Next, Some(i)) if i + 1 < s.cues.len() => i + 1,
            _ => 0,
        }
    }

    /// MA3 Load: loads cue `number`, so the sequence starts there next
    /// (see [`EngineState::loaded`]). On a sequence a Flash or Temp holds
    /// on, the cue plays at once with its fade (Pult addition: change a
    /// bump's look while it is held), which uses the load up like any play.
    pub fn load(
        &mut self,
        show: &Show,
        seq: SequenceId,
        number: f64,
        now: f64,
    ) -> Result<(), StateError> {
        let s = show
            .sequence(seq)
            .ok_or(StateError::Unknown("sequence", seq))?;
        let idx = s
            .cues
            .iter()
            .position(|c| (c.number - number).abs() < 1e-4)
            .ok_or(StateError::NoCue(number, "load"))?;
        let held = self
            .playbacks
            .get(&seq)
            .is_some_and(|p| p.release.is_none() && p.temporary);
        if held {
            if self.playbacks[&seq].cue != idx {
                let from = self.playbacks.get(&seq).map(|p| p.cue);
                self.start_cue(show, seq, from, idx, now);
                self.playbacks.get_mut(&seq).unwrap().temporary = true;
            }
            // Played at once: nothing left loaded (Restart Mode Current
            // brings it back on the next bump).
            self.loaded.remove(&seq);
            self.last_cue.insert(seq, s.cues[idx].number);
        } else {
            self.loaded.insert(seq, s.cues[idx].number);
        }
        Ok(())
    }

    pub fn back(&mut self, show: &Show, seq: SequenceId, now: f64) -> Result<(), StateError> {
        let s = show
            .sequence(seq)
            .ok_or(StateError::Unknown("sequence", seq))?;
        if s.cues.is_empty() {
            return Err(StateError::EmptySequence(seq));
        }
        let (from, prev) = match self.playbacks.get(&seq).filter(|p| p.release.is_none()) {
            None => (None, s.cues.len() - 1),
            Some(p) if p.cue > 0 => (Some(p.cue), p.cue - 1),
            Some(p) if s.wrap => (Some(p.cue), s.cues.len() - 1),
            Some(p) => (Some(p.cue), 0),
        };
        self.start_cue(show, seq, from, prev, now);
        Ok(())
    }

    pub fn goto(
        &mut self,
        show: &Show,
        seq: SequenceId,
        cue: usize,
        now: f64,
    ) -> Result<(), StateError> {
        let s = show
            .sequence(seq)
            .ok_or(StateError::Unknown("sequence", seq))?;
        if cue >= s.cues.len() {
            return Err(StateError::Unknown("cue index", cue as u32));
        }
        let from = self.playbacks.get(&seq).map(|p| p.cue);
        self.loaded.remove(&seq);
        // MA3 Goto asserts: tracked values are sent again.
        self.start_cue_with(show, seq, from, cue, now, true);
        Ok(())
    }

    /// Turns a sequence off, fading out over its `off_fade`. Off during a
    /// release fade cuts it.
    pub fn off(&mut self, show: &Show, seq: SequenceId, now: f64) {
        let fade = show.sequence(seq).map(|s| s.off_fade).unwrap_or(0.0);
        // Off on a paused sequence must still go off: resume it first, or the
        // release fade would stay frozen and the look would never leave stage.
        if self
            .playbacks
            .get(&seq)
            .is_some_and(|p| p.paused_at.is_some())
        {
            self.pause(seq, now);
        }
        match self.playbacks.get_mut(&seq) {
            Some(p) if p.release.is_none() && fade > 0.0 => {
                p.release = Some(Release {
                    started_at: p.time(now),
                    fade,
                });
                p.flash = false;
            }
            _ => {
                self.playbacks.remove(&seq);
            }
        }
    }

    /// Pause toggles: fades, release fades and triggers freeze, and resume
    /// carries on from where they stopped.
    pub fn pause(&mut self, seq: SequenceId, now: f64) {
        let Some(p) = self.playbacks.get_mut(&seq) else {
            return;
        };
        match p.paused_at.take() {
            Some(t) => {
                let d = now - t;
                p.started_at += d;
                p.starts.shift(d);
                p.from_starts.shift(d);
                p.taken.iter_mut().for_each(|e| e.started += d);
                let own = format!("q{seq}:");
                for (k, m) in &mut self.phaser_clocks {
                    if let (true, Some(s)) = (k.starts_with(&own), &mut m.since_start) {
                        s.0 += d;
                    }
                }
                if let Some(r) = &mut p.release {
                    r.started_at += d;
                }
            }
            None => p.paused_at = Some(now),
        }
    }

    /// Flash press (`on = true`) and release. Pressing on a sequence that
    /// isn't running starts its first cue just for the flash.
    pub fn flash(
        &mut self,
        show: &Show,
        seq: SequenceId,
        on: bool,
        now: f64,
    ) -> Result<(), StateError> {
        let s = show
            .sequence(seq)
            .ok_or(StateError::Unknown("sequence", seq))?;
        if on {
            let running = self
                .playbacks
                .get(&seq)
                .is_some_and(|p| p.release.is_none());
            if !running {
                if s.cues.is_empty() {
                    return Err(StateError::EmptySequence(seq));
                }
                let first = self.start_index(s);
                self.start_cue(show, seq, None, first, now);
                self.playbacks.get_mut(&seq).unwrap().temporary = true;
            }
            self.playbacks.get_mut(&seq).unwrap().flash = true;
        } else if let Some(p) = self.playbacks.get_mut(&seq) {
            p.flash = false;
            if p.temporary {
                self.playbacks.remove(&seq);
            }
        }
        Ok(())
    }

    /// MA3 Page: changes which executors the slots reach. Running
    /// sequences keep running; fader levels stay with their executors.
    pub fn set_page(&mut self, page: u16) {
        self.page = page.clamp(1, crate::MAX_PAGE);
    }

    /// Executor at a slot on a page (the current page if `None`); a fixed
    /// executor covers its slot on every page (see [`Show::visible_executor`]).
    pub fn executor_at(
        &self,
        show: &Show,
        page: Option<u16>,
        slot: u16,
    ) -> Result<ExecutorId, StateError> {
        let page = page.unwrap_or(self.page);
        show.visible_executor(page, slot)
            .map(|e| e.id)
            .ok_or(StateError::EmptySlot(page, slot))
    }

    fn start_cue(
        &mut self,
        show: &Show,
        seq: SequenceId,
        from: Option<usize>,
        cue: usize,
        now: f64,
    ) {
        self.start_cue_with(show, seq, from, cue, now, false);
    }

    /// Starts cue `cue`. A Go (MA3) only sends what the cue stores or
    /// changes; tracked values keep the LTP order they were sent with, so
    /// they do not take fixtures back from a sequence triggered since.
    /// `assert` (Goto, a cue with Assert, a sequence starting) sends
    /// everything again.
    fn start_cue_with(
        &mut self,
        show: &Show,
        seq: SequenceId,
        from: Option<usize>,
        cue: usize,
        now: f64,
        assert: bool,
    ) {
        let Some(s) = show.sequence(seq) else { return };
        // While it fades off, a sequence starts fresh; what it still shows
        // is in the fade source.
        let running = self.playbacks.get(&seq).filter(|p| p.release.is_none());
        let from = from.filter(|_| running.is_some());
        let from_starts = running.map(|p| p.starts.clone()).unwrap_or_default();
        let source = crate::render::fade_source(show, self, s, cue, now);
        let (key_order, tracked) = self.kept(show, s, from, cue, assert);
        if let Some(c) = s.cues.get(cue) {
            self.last_cue.insert(seq, c.number);
            // Playing the loaded cue uses the load up (MA3 Load).
            if self
                .loaded
                .get(&seq)
                .is_some_and(|n| (n - c.number).abs() < 1e-4)
            {
                self.loaded.remove(&seq);
            }
        }
        self.trigger_counter += 1;
        // A held flash survives a Go; anything else starts fresh.
        let flash = self
            .playbacks
            .get(&seq)
            .is_some_and(|p| p.flash && p.release.is_none());
        let rate = self.playbacks.get(&seq).map(|p| p.rate).unwrap_or(1.0);
        self.playbacks.insert(
            seq,
            Playback {
                cue,
                from_cue: from,
                started_at: now,
                trigger_order: self.trigger_counter,
                paused_at: None,
                release: None,
                flash,
                temporary: false,
                rate,
                manual: None,
                from_values: Some(source.values),
                release_to: BTreeMap::new(),
                key_order,
                starts: PhaserStarts { cue: now, tracked },
                from_starts,
                taken: source.taken,
            },
        );
        self.off_exclusive(show, seq, now);
        self.off_overridden(show, seq, now);
    }

    /// Exclusive groups: a cue starting in `by` turns off every other
    /// running sequence in its group, with their own off fades.
    fn off_exclusive(&mut self, show: &Show, by: SequenceId, now: f64) {
        let Some(group) = show.sequence(by).and_then(|s| s.exclusive_group) else {
            return;
        };
        let victims: Vec<SequenceId> = self
            .playbacks
            .iter()
            .filter(|(id, p)| **id != by && p.release.is_none())
            .filter(|(id, _)| {
                show.sequence(**id)
                    .is_some_and(|s| s.exclusive_group == Some(group))
            })
            .map(|(id, _)| *id)
            .collect();
        for v in victims {
            self.off(show, v, now);
        }
    }

    /// What a cue change keeps, as it is tracked and the same before and
    /// after: the LTP orders of values (see `Playback::key_order`) and the
    /// starts of phaser lines (see [`PhaserStarts`]).
    fn kept(
        &self,
        show: &Show,
        s: &Sequence,
        from: Option<usize>,
        cue: usize,
        assert: bool,
    ) -> (BTreeMap<(FixtureId, Attribute), u64>, BTreeMap<String, f64>) {
        let mut out = BTreeMap::new();
        let mut starts = BTreeMap::new();
        let (Some(from), Some(pb)) = (from, self.playbacks.get(&s.id)) else {
            return (out, starts);
        };
        let asserts = s.cues.get(cue).is_some_and(|c| !c.assert.is_none());
        if assert || asserts || !s.tracking || from >= s.cues.len() {
            return (out, starts);
        }
        let to = crate::render::cue_values_shared(show, self, s, cue);
        let was = crate::render::cue_values_shared(show, self, s, from);
        for (k, c) in to.iter() {
            if c.own {
                continue;
            }
            if was.get(k).is_some_and(|w| (w.v - c.v).abs() < 1e-6) {
                out.insert(k.clone(), pb.order(k));
            }
        }
        // Tracked phaser lines the same: their keys keep their order too.
        let was = crate::render::cue_phaser_lines(show, s, from);
        for (l, ci) in crate::render::cue_phaser_lines(show, s, cue) {
            let Some(clock) = phaser_line_clock(&l, Some(s.id)) else {
                continue;
            };
            if ci == cue || !was.iter().any(|(w, _)| crate::render::same_line(w, &l)) {
                starts.remove(&clock);
                continue;
            }
            starts.insert(clock, pb.starts.of(&l, s.id));
            for k in crate::render::phaser_keys(show, &l) {
                out.insert(k.clone(), pb.order(&k));
            }
        }
        (out, starts)
    }

    /// MA3 Off when Overridden: after `by` was triggered, sequences with
    /// that setting that no longer control anything go off.
    fn off_overridden(&mut self, show: &Show, by: SequenceId, now: f64) {
        let victims: Vec<SequenceId> = self
            .playbacks
            .iter()
            .filter(|(id, p)| **id != by && p.release.is_none())
            .filter(|(id, _)| show.sequence(**id).is_some_and(|s| s.off_when_overridden))
            .map(|(id, _)| *id)
            .collect();
        for v in victims {
            if crate::render::overridden(show, self, v) {
                self.off(show, v, now);
            }
        }
    }

    /// Executor wrappers, as controllers address executors not sequences.
    pub fn executor_sequence(show: &Show, exec: ExecutorId) -> Result<SequenceId, StateError> {
        match show.executor(exec).map(|e| &e.assignment) {
            Some(Assignment::Sequence(s)) => Ok(*s),
            Some(_) => Err(StateError::NotASequence(exec)),
            None => Err(StateError::Unknown("executor", exec)),
        }
    }

    /// Advances `Follow` and `Wait` triggers. Call once per frame before
    /// rendering. Returns true if anything changed.
    pub fn tick(&mut self, show: &Show, now: f64) -> bool {
        self.last_now = now;
        self.apply_rates(show, now);
        let mut changed = false;
        self.transitions
            .retain(|_, t| now - t.started_at < t.fade as f64);
        let ending = std::mem::take(&mut self.ending_phasers);
        self.ending_phasers = ending
            .into_iter()
            .filter(|e| {
                crate::render::ending_duration(show, self, e)
                    .is_some_and(|d| now - e.stopped_at < d)
            })
            .collect();
        for (id, p) in &mut self.playbacks {
            if p.taken.is_empty() {
                continue;
            }
            let cue = show.sequence(*id).and_then(|s| s.cues.get(p.cue));
            let (elapsed, share) = (
                p.cue_elapsed(show, cue, now),
                cue.and_then(|c| p.manual_share(show, c)),
            );
            p.taken
                .retain(|e| e.keys.values().any(|k| k.weight_at(elapsed, share) > 0.0));
        }
        let ids: Vec<_> = self.playbacks.keys().copied().collect();
        for id in ids {
            let Some(s) = show.sequence(id) else {
                // Sequence deleted from the show while running.
                self.playbacks.remove(&id);
                changed = true;
                continue;
            };
            let p = &self.playbacks[&id];
            if p.release.is_some() && p.release_level(now) <= 0.0 {
                self.playbacks.remove(&id);
                changed = true;
                continue;
            }
            if p.paused_at.is_some() || p.release.is_some() || p.manual.is_some() {
                continue;
            }
            let next = p.cue + 1;
            let Some(cur) = s.cues.get(p.cue) else {
                continue;
            };
            let rate = p.rate.max(MIN_RATE) as f64;
            let Some(next_cue) = s.cues.get(next) else {
                // Last cue: the OffCue trigger (MA3) turns the sequence off by itself.
                let due = match s.off_trigger {
                    Trigger::Go => None,
                    Trigger::Follow => Some(p.started_at + cue_duration(show, cur) / rate),
                    Trigger::Wait { seconds } => Some(p.started_at + seconds as f64 / rate),
                };
                if due.is_some_and(|t| now >= t) && !s.wrap {
                    self.off(show, id, now);
                    changed = true;
                }
                continue;
            };
            let due = match next_cue.trigger {
                Trigger::Go => None,
                Trigger::Follow => Some(p.started_at + cue_duration(show, cur) / rate),
                Trigger::Wait { seconds } => Some(p.started_at + seconds as f64 / rate),
            };
            if let Some(t) = due {
                if now >= t {
                    let (from, flash, temporary) = (Some(p.cue), p.flash, p.temporary);
                    // Start at the due time, not `now`, so timing does not drift.
                    self.start_cue(show, id, from, next, t);
                    let p = self.playbacks.get_mut(&id).unwrap();
                    p.flash = flash;
                    p.temporary = temporary;
                    changed = true;
                }
            }
        }
        changed
    }

    // ---- programmer ----------------------------------------------------

    /// Replaces the selection with these fixtures.
    pub fn select(&mut self, fixtures: Vec<FixtureId>) {
        self.programmer.sources = fixtures.into_iter().map(SelectionSource::Fixture).collect();
        self.programmer.start_grid();
        self.rebuild_selection(None);
    }

    /// MA3: once a value has been given, the next selection starts anew
    /// (Add becomes Replace); taking fixtures out still works on the old one.
    /// A tap (Toggle) starts anew too; Remove works on the old selection.
    fn fresh_mode(&mut self, mode: SelectMode) -> SelectMode {
        let fresh = std::mem::take(&mut self.programmer.fresh);
        match mode {
            SelectMode::Add | SelectMode::Toggle if fresh => SelectMode::Replace,
            m => m,
        }
    }

    pub fn select_group(&mut self, show: &Show, group: GroupId) -> Result<(), StateError> {
        self.select_group_mode(show, group, SelectMode::Replace)
    }

    /// Fixture selection with a mode (Replace, Add `+`, Remove `-`, Toggle).
    pub fn select_fixtures(&mut self, show: &Show, fixtures: Vec<FixtureId>, mode: SelectMode) {
        let mode = self.fresh_mode(mode);
        let before = self.programmer.selection.clone();
        let p = &mut self.programmer;
        match mode {
            SelectMode::Replace => {
                p.sources = fixtures.into_iter().map(SelectionSource::Fixture).collect();
                p.start_grid();
            }
            SelectMode::Add => {
                for f in fixtures {
                    if !p.selection.contains(&f)
                        && !p.sources.contains(&SelectionSource::Fixture(f))
                    {
                        p.sources.push(SelectionSource::Fixture(f));
                    }
                }
            }
            SelectMode::Remove => remove_fixtures(show, &mut p.sources, &fixtures),
            SelectMode::Toggle => {
                // rebuild_selection compares with the selection before.
                for f in fixtures {
                    // A cell counts as selected when its fixture is.
                    let on = p.selection.contains(&f)
                        || (f.is_cell() && p.selection.contains(&f.main()));
                    if on {
                        remove_fixtures(show, &mut p.sources, &[f]);
                    } else {
                        p.sources.push(SelectionSource::Fixture(f));
                    }
                    p.selection = flatten(show, &p.sources);
                }
                p.selection = before.clone();
            }
        }
        self.rebuild_selection(Some(show));
        self.first_step_on_new_selection(&before, mode);
    }

    /// A new selection starts at step 1: the first value on it is a plain
    /// value, not a phaser by accident. Picking the same fixtures again or
    /// taking some out keeps the step.
    fn first_step_on_new_selection(&mut self, before: &[FixtureId], mode: SelectMode) {
        let p = &mut self.programmer;
        let was: BTreeSet<&FixtureId> = before.iter().collect();
        let now: BTreeSet<&FixtureId> = p.selection.iter().collect();
        if (mode == SelectMode::Replace && now != was) || !now.is_subset(&was) {
            p.phaser_step = 0;
            p.all_steps = false;
        }
    }

    /// Group selection with a mode. Groups stay groups in the selection.
    pub fn select_group_mode(
        &mut self,
        show: &Show,
        group: GroupId,
        mode: SelectMode,
    ) -> Result<(), StateError> {
        let g = show
            .group(group)
            .ok_or(StateError::Unknown("group", group))?;
        let mode = self.fresh_mode(mode);
        let before = self.programmer.selection.clone();
        let p = &mut self.programmer;
        let src = SelectionSource::Group(group);
        match mode {
            SelectMode::Replace => {
                p.sources = vec![src];
                p.start_grid();
            }
            SelectMode::Add => {
                if !p.sources.contains(&src) {
                    p.sources.push(src);
                }
            }
            SelectMode::Remove => {
                p.sources.retain(|s| *s != src);
                remove_fixtures(show, &mut p.sources, &g.fixtures);
            }
            SelectMode::Toggle => {
                if p.sources.contains(&src) {
                    p.sources.retain(|s| *s != src);
                    remove_fixtures(show, &mut p.sources, &g.fixtures);
                } else {
                    p.sources.push(src);
                }
            }
        }
        self.rebuild_selection(Some(show));
        self.first_step_on_new_selection(&before, mode);
        Ok(())
    }

    fn rebuild_selection(&mut self, show: Option<&Show>) {
        let p = &mut self.programmer;
        let was_plain = p.grid.is_empty();
        let old: Vec<(FixtureId, (i32, i32, i32))> =
            p.selection.iter().copied().zip(p.grid_cells()).collect();
        p.selection = match show {
            Some(show) => flatten(show, &p.sources),
            None => p
                .sources
                .iter()
                .filter_map(|s| match s {
                    SelectionSource::Fixture(f) => Some(*f),
                    SelectionSource::Group(_) => None,
                })
                .collect(),
        };
        // Fixtures still selected keep their cells (a plain row closes up);
        // new ones go to the grid cursor (MA3).
        let sel = p.selection.clone();
        let kept: Vec<FixtureId> = sel
            .iter()
            .copied()
            .filter(|f| old.iter().any(|(o, _)| o == f))
            .collect();
        let mut cells: Vec<GridCell> = Vec::with_capacity(sel.len());
        if was_plain {
            let at_end = p.cursor == GridPos::new(old.len() as i32, 0, 0);
            cells.extend(kept.iter().enumerate().map(|(k, f)| GridCell {
                fixture: *f,
                x: k as i32,
                y: 0,
                z: 0,
            }));
            if at_end {
                p.cursor = GridPos::new(kept.len() as i32, 0, 0);
            }
        } else {
            cells.extend(kept.iter().map(|f| {
                let (x, y, z) = old.iter().find(|(o, _)| o == f).unwrap().1;
                GridCell {
                    fixture: *f,
                    x,
                    y,
                    z,
                }
            }));
        }
        let new: Vec<FixtureId> = sel.iter().copied().filter(|f| !kept.contains(f)).collect();
        if !new.is_empty() {
            place_at_cursor(
                show,
                &p.sources,
                &new,
                &mut cells,
                &mut p.cursor,
                &mut p.cursor_to,
                p.cursor_mode,
            );
        }
        cells.sort_by_key(|c| sel.iter().position(|f| *f == c.fixture));
        let plain = GridPos::is_row(cells.iter().map(|c| c.pos()));
        p.grid = if plain { Vec::new() } else { cells };
        p.step = None;
        p.selection_group = match p.sources.as_slice() {
            [SelectionSource::Group(g)] => Some(*g),
            _ => None,
        };
    }

    /// Keeps running playbacks on the same cue, by cue number, after the
    /// show changed (a cue stored before the current one, a cue deleted or
    /// renumbered). Playbacks hold cue indexes, so without this a Store Cue
    /// 1.5 while cue 3 runs would make cue 2.5 the current cue and change the
    /// stage output. A playback whose current cue was deleted goes off.
    pub fn follow_cues(&mut self, old: &Show, new: &Show) {
        let mut gone = Vec::new();
        for (seq, pb) in self.playbacks.iter_mut() {
            let (Some(o), Some(n)) = (old.sequence(*seq), new.sequence(*seq)) else {
                continue;
            };
            let map = |i: usize| -> Option<usize> {
                let cue = o.cues.get(i)?;
                // The same cue by its stable id (renumbered, moved, edited).
                if cue.id != 0 {
                    return n.cue_index_by_id(cue.id);
                }
                let num = cue.number;
                if let Some(j) = n.cues.iter().position(|c| c.number == num) {
                    return Some(j);
                }
                // Renumbered: same count, and exactly one number is new.
                if o.cues.len() == n.cues.len() {
                    let mut fresh = n
                        .cues
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| !o.cues.iter().any(|x| x.number == c.number));
                    if let (Some((j, _)), None) = (fresh.next(), fresh.next()) {
                        return Some(j);
                    }
                }
                None
            };
            if o.cues.get(pb.cue).is_none() {
                continue;
            }
            match map(pb.cue) {
                Some(i) => pb.cue = i,
                None => gone.push(*seq),
            }
            pb.from_cue = pb.from_cue.and_then(map);
            // Fixtures deleted or renumbered away no longer fade.
            if let Some(m) = &mut pb.from_values {
                m.retain(|(f, _), _| new.unit(*f).is_some());
            }
            pb.release_to.retain(|(f, _), _| new.unit(*f).is_some());
        }
        for seq in gone {
            self.playbacks.remove(&seq);
        }
        // A loaded cue (kept by number) follows its cue when renumbered.
        self.loaded.retain(|seq, num| {
            let (Some(o), Some(n)) = (old.sequence(*seq), new.sequence(*seq)) else {
                return true;
            };
            let Some(id) = o.cues.iter().find(|c| c.number == *num).map(|c| c.id) else {
                return true;
            };
            match n.cue_index_by_id(id) {
                Some(j) => {
                    *num = n.cues[j].number;
                    true
                }
                None => id == 0,
            }
        });
    }

    /// Cycles run by a phaser at time `t` with its current `rate` (cycles
    /// per second), continuing from its last speed change.
    pub fn phaser_cycles(&self, key: &str, t: f64, rate: f64) -> f64 {
        match self.phaser_clocks.get(key) {
            Some(m) => m.cycles + (t - m.at) * rate,
            None => t * rate,
        }
    }

    /// The same counted from the line's `start` (Sync off, NShot).
    pub fn phaser_cycles_since(&self, key: &str, start: f64, t: f64, rate: f64) -> f64 {
        match self.phaser_clocks.get(key).and_then(|m| m.since_start) {
            Some((at, c)) if at >= start => c + (t - at) * rate,
            _ => (t - start).max(0.0) * rate,
        }
    }

    /// Speed of every phaser now (speed masters, Learn, BPM).
    pub fn phaser_rates(&self, show: &Show) -> BTreeMap<String, PhaserRate> {
        // Every running phaser line, keyed as the render keys its clocks
        // (one per line, plus one per attribute with its own speed).
        let p = &self.programmer;
        type Running<'a> = (
            std::borrow::Cow<'a, CueLine>,
            Option<SequenceId>,
            Option<f64>,
            Option<f64>,
        );
        let mut lines: Vec<Running> = p
            .inactive_lines
            .iter()
            .chain(&p.lines)
            .map(|l| {
                let start = phaser_key(l).and_then(|k| p.phaser_started.get(&k).copied());
                (std::borrow::Cow::Borrowed(l), None, start, None)
            })
            .collect();
        for (id, pb) in &self.playbacks {
            if let Some(seq) = show.sequence(*id) {
                lines.extend(
                    crate::render::sequence_phaser_lines_now(show, seq, pb)
                        .into_iter()
                        .map(|l| {
                            let start = pb.starts.of(&l, *id);
                            (l, Some(*id), Some(start), pb.paused_at)
                        }),
                );
                lines.extend(pb.taken.iter().map(|e| {
                    let line = std::borrow::Cow::Borrowed(&e.line);
                    (line, Some(e.seq), Some(e.started), pb.paused_at)
                }));
            }
        }
        let mut out = BTreeMap::new();
        for (l, seq, start, paused_at) in &lines {
            let (seq, start, paused_at) = (*seq, *start, *paused_at);
            let (Some(ph), Some(key)) = (l.phaser(show), phaser_line_clock(l, seq)) else {
                continue;
            };
            let speed = crate::render::phaser_speed(show, self, ph, seq);
            for a in crate::phaser::attributes(ph) {
                out.insert(
                    phaser_clock_key(&key, ph, &a),
                    PhaserRate {
                        rate: crate::phaser::attr_rate(ph, &a, speed),
                        start,
                        paused_at,
                    },
                );
            }
        }
        out
    }

    /// After a command or controller move: phasers whose rate changed carry
    /// on from where they were at `now` (`before` = [`Self::phaser_rates`]
    /// from before the change).
    pub fn rebase_phaser_clocks(
        &mut self,
        before: &BTreeMap<String, PhaserRate>,
        show: &Show,
        now: f64,
    ) {
        let after = self.phaser_rates(show);
        for (key, old) in before {
            match after.get(key) {
                Some(new) if new.rate != old.rate => {
                    let at = new.paused_at.unwrap_or(now);
                    let mark = ClockMark {
                        at,
                        cycles: self.phaser_cycles(key, at, old.rate),
                        since_start: new
                            .start
                            .map(|s| (at, self.phaser_cycles_since(key, s, at, old.rate))),
                    };
                    self.phaser_clocks.insert(key.clone(), mark);
                }
                Some(_) => {}
                None => {
                    self.phaser_clocks.remove(key);
                }
            }
        }
    }

    /// Programmer lines that ran a phaser of the old phaser pool run the
    /// preset it became (see `Show::migrate_legacy_phasers_map`); lines
    /// whose phaser is gone are dropped.
    pub fn follow_legacy_phasers(
        &mut self,
        map: &BTreeMap<crate::model::PhaserId, crate::model::PresetId>,
    ) {
        let p = &mut self.programmer;
        for lines in [&mut p.lines, &mut p.inactive_lines] {
            lines.retain_mut(|l| match &l.content {
                LineContent::Phaser(ph) if ph.legacy_ref => match map.get(&ph.id) {
                    Some(id) => {
                        l.content = LineContent::Preset(*id);
                        true
                    }
                    None => false,
                },
                _ => true,
            });
        }
    }

    /// Follows a Move of a group, phaser or sequence to another pool slot
    /// (see `edit::Edit::MovePoolItem`): the selection, programmer lines and
    /// a running sequence keep working under the new number.
    pub fn move_pool_item(&mut self, pool: crate::edit::Pool, from: u32, to: u32) {
        use crate::edit::Pool;
        if from == to {
            return;
        }
        let p = &mut self.programmer;
        let lines = p
            .lines
            .iter_mut()
            .chain(p.inactive_lines.iter_mut())
            .chain(self.ending_phasers.iter_mut().map(|e| &mut e.line))
            .chain(
                self.playbacks
                    .values_mut()
                    .flat_map(|p| p.taken.iter_mut().map(|e| &mut e.line)),
            );
        match pool {
            Pool::Group => {
                for l in lines {
                    if l.target == Target::Group(from) {
                        l.target = Target::Group(to);
                    }
                }
                for s in &mut p.sources {
                    if *s == SelectionSource::Group(from) {
                        *s = SelectionSource::Group(to);
                    }
                }
                if p.selection_group == Some(from) {
                    p.selection_group = Some(to);
                }
            }
            Pool::Sequence => {
                if let Some(pb) = self.playbacks.remove(&from) {
                    self.playbacks.insert(to, pb);
                }
                if self.swap.remove(&from) {
                    self.swap.insert(to);
                }
                if let Some(pv) = &mut self.preview {
                    if pv.sequence == from {
                        pv.sequence = to;
                    }
                }
            }
            Pool::Shape => {
                for l in lines {
                    if let LineContent::Phaser(ph) = &mut l.content {
                        if ph.shape == Some(from) {
                            ph.shape = Some(to);
                        }
                    }
                }
            }
            Pool::Preset | Pool::Matricks | Pool::Appearance => {}
        }
    }

    /// Follows a fixture renumbering (see `edit::renumber_fixtures`): the
    /// programmer keeps its selection and values, running cues and phasers
    /// carry on where they are.
    pub fn renumber_fixtures(&mut self, r: &Renumber) {
        fn source(s: &mut SelectionSource) -> Option<&mut FixtureId> {
            match s {
                SelectionSource::Fixture(f) => Some(f),
                SelectionSource::Group(_) => None,
            }
        }
        let p = &mut self.programmer;
        r.list(&mut p.selection, |f| Some(f));
        r.list(&mut p.grid, |c| Some(&mut c.fixture));
        r.list(&mut p.sources, source);
        for (sources, grid, _) in &mut p.up {
            r.list(sources, source);
            r.list(grid, |c| Some(&mut c.fixture));
        }
        r.keys(&mut p.values, |f| f);
        r.keys(&mut p.inactive_values, |f| f);
        r.keys(&mut p.timing, |f| f);
        p.lines.retain_mut(|l| r.line(l));
        p.inactive_lines.retain_mut(|l| r.line(l));

        r.keys(&mut self.transitions, |k| &mut k.0);
        self.ending_phasers.retain_mut(|e| r.line(&mut e.line));
        renumber_clocks(&mut self.phaser_clocks, r);
        for pb in self.playbacks.values_mut() {
            if let Some(m) = &mut pb.from_values {
                r.keys(m, |k| &mut k.0);
            }
            r.keys(&mut pb.release_to, |k| &mut k.0);
            r.keys(&mut pb.key_order, |k| &mut k.0);
            renumber_clocks(&mut pb.starts.tracked, r);
            renumber_clocks(&mut pb.from_starts.tracked, r);
            pb.taken.retain_mut(|t| {
                r.keys(&mut t.keys, |k| &mut k.0);
                r.line(&mut t.line)
            });
        }
    }

    /// Refreshes the selection after the show changed (group edits, deleted
    /// fixtures or groups).
    pub fn refresh_selection(&mut self, show: &Show) {
        let p = &mut self.programmer;
        p.sources.retain(|s| match s {
            SelectionSource::Group(g) => show.group(*g).is_some(),
            SelectionSource::Fixture(f) => show.unit(*f).is_some(),
        });
        let step = p.step;
        self.rebuild_selection(Some(show));
        let p = &mut self.programmer;
        let n = p.step_count();
        p.step = step.filter(|i| *i < n);
    }

    /// Next: step to the next fixture of the selection (MA3 Next).
    pub fn select_next(&mut self) -> Result<(), StateError> {
        let p = &self.programmer;
        let n = p.step_count();
        if n == 0 {
            return Err(StateError::NoSelection);
        }
        self.programmer.step = Some(self.programmer.step.map(|i| (i + 1) % n).unwrap_or(0));
        Ok(())
    }

    /// Goes straight to one Next/Prev step (a tap in the selection grid).
    pub fn select_step(&mut self, step: usize) -> Result<(), StateError> {
        if step >= self.programmer.step_count() {
            return Err(StateError::NoSelection);
        }
        self.programmer.step = Some(step);
        Ok(())
    }

    /// Prev: step to the previous fixture of the selection.
    pub fn select_prev(&mut self) -> Result<(), StateError> {
        let p = &self.programmer;
        let n = p.step_count();
        if n == 0 {
            return Err(StateError::NoSelection);
        }
        self.programmer.step = Some(
            self.programmer
                .step
                .map(|i| (i + n - 1) % n)
                .unwrap_or(n - 1),
        );
        Ok(())
    }

    /// Back from Next/Prev stepping to the whole selection.
    pub fn select_all_steps(&mut self) {
        self.programmer.step = None;
    }

    /// Sets the selection grid (empty = one row). Cells of fixtures that
    /// are not selected are dropped.
    pub fn set_grid(&mut self, show: &Show, cells: Vec<GridCell>) {
        let p = &mut self.programmer;
        p.grid = cells
            .into_iter()
            .filter(|c| p.selection.contains(&c.fixture))
            .collect();
        p.cursor_after_grid();
        let n = p.step_count();
        if p.step.is_some_and(|s| s >= n) {
            p.step = None;
        }
        // Y / Z steps past the end show all again.
        let places = p.places();
        for (k, a) in [&mut p.matricks.y, &mut p.matricks.z]
            .into_iter()
            .enumerate()
        {
            let units = places.first().map_or(0, |pl| pl[k + 1].units);
            if a.step.is_some_and(|s| s >= units) {
                a.step = None;
            }
        }
        self.respread_phasers(show);
    }

    /// MA3 grid cursor: where the next selected fixture goes, and how the
    /// cursor moves after each selection. Parts left out stay; two cells
    /// span an area.
    pub fn set_grid_cursor(
        &mut self,
        at: Option<(GridPos, Option<GridPos>)>,
        mode: Option<GridCursor>,
    ) {
        let p = &mut self.programmer;
        if let Some(m) = mode {
            p.cursor_mode = m;
        }
        if let Some((a, b)) = at {
            let b = b.unwrap_or(a);
            let (lo, hi) = GridPos::bounds([a, b]).unwrap_or((a, b));
            p.cursor = lo;
            p.cursor_to = (hi != lo).then_some(hi);
        }
    }

    /// MA3 Down: the selected fixtures become their cells (sub-fixtures).
    /// Each fixture's grid cell widens into its cells, along X or as its
    /// type arranges them ([`grid_store`]), so the fixtures keep their
    /// places and MAtricks can count cells.
    pub fn select_down(&mut self, show: &Show) -> Result<(), StateError> {
        let p = &self.programmer;
        let subs: Vec<Vec<FixtureId>> = p
            .selection
            .iter()
            .map(|f| match show.with_cells(*f) {
                c if c.len() > 1 => c[1..].to_vec(),
                _ => vec![*f],
            })
            .collect();
        if subs.iter().zip(&p.selection).all(|(s, f)| s == &[*f]) {
            return Err(StateError::NoCells);
        }
        let inside: Vec<Vec<GridPos>> = subs
            .iter()
            .map(|s| match show.unit(s[0]) {
                Some(u) if s.len() > 1 && u.mode.cell_grid.len() == s.len() => {
                    u.mode.cell_grid.clone()
                }
                _ => (0..s.len() as i32).map(|x| GridPos::new(x, 0, 0)).collect(),
            })
            .collect();
        // Every fixture gets the same room: the largest arrangement.
        let (_, far) = GridPos::bounds(inside.iter().flatten().copied()).unwrap_or_default();
        let grid: Vec<GridCell> = subs
            .iter()
            .zip(&inside)
            .zip(p.grid_cells())
            .flat_map(|((s, cells), (x, y, z))| {
                let at = GridPos::new(x * (far.x + 1), y * (far.y + 1), z * (far.z + 1));
                s.iter()
                    .zip(cells)
                    .map(move |(f, c)| GridCell::at(*f, at + *c))
            })
            .collect();
        let p = &mut self.programmer;
        p.up.push((
            std::mem::take(&mut p.sources),
            std::mem::take(&mut p.grid),
            p.cursor,
        ));
        p.sources = grid
            .iter()
            .map(|c| SelectionSource::Fixture(c.fixture))
            .collect();
        p.selection = grid.iter().map(|c| c.fixture).collect();
        let plain = GridPos::is_row(grid.iter().map(|c| c.pos()));
        p.grid = if plain { Vec::new() } else { grid };
        p.cursor_after_grid();
        p.step = None;
        p.selection_group = None;
        Ok(())
    }

    /// MA3 Up: back to the selection before the last Down.
    pub fn select_up(&mut self, show: &Show) -> Result<(), StateError> {
        let p = &mut self.programmer;
        let (sources, grid, cursor) = p.up.pop().ok_or(StateError::NotDown)?;
        p.selection = flatten(show, &sources);
        p.selection_group = match sources.as_slice() {
            [SelectionSource::Group(g)] => Some(*g),
            _ => None,
        };
        p.sources = sources;
        p.grid = grid;
        p.grid.retain(|c| p.selection.contains(&c.fixture));
        p.cursor = cursor;
        p.cursor_to = None;
        p.step = None;
        Ok(())
    }

    /// New MAtricks; a Next/Prev step that no longer exists ends stepping.
    pub fn set_matricks(&mut self, show: &Show, m: Matricks) {
        let p = &mut self.programmer;
        if m.align != p.matricks.align {
            p.align_on = None;
        }
        p.matricks = m;
        let n = p.step_count();
        if p.step.is_some_and(|s| s >= n) {
            p.step = None;
        }
        // Y / Z steps past the end show all again.
        let places = p.places();
        for (k, a) in [&mut p.matricks.y, &mut p.matricks.z]
            .into_iter()
            .enumerate()
        {
            let units = places.first().map_or(0, |pl| pl[k + 1].units);
            if a.step.is_some_and(|s| s >= units) {
                a.step = None;
            }
        }
        self.respread_phasers(show);
    }

    /// Phasers already running on this selection take its spread as it is
    /// now (Blocks 4 or a turned grid after the phaser was applied).
    fn respread_phasers(&mut self, show: &Show) {
        let slots = self.programmer.phaser_slots();
        let targets = self.programmer.targets();
        for l in &mut self.programmer.lines {
            let spreads = l.phaser(show).is_some() || l.range(show).is_some();
            if !spreads || !targets.contains(&l.target) {
                continue;
            }
            let fixtures: BTreeSet<FixtureId> = show.line_targets(l).into_iter().collect();
            l.spread = slots
                .iter()
                .filter(|(f, _)| fixtures.contains(f))
                .map(|(f, s)| (*f, *s))
                .collect();
        }
    }

    pub(crate) fn selected_with(
        &self,
        show: &Show,
        attr: &Attribute,
    ) -> Result<Vec<FixtureId>, StateError> {
        let sel = self.programmer.active_selection();
        if sel.is_empty() {
            return Err(StateError::NoSelection);
        }
        Ok(show.expand(&sel, attr))
    }

    /// Fan positions for the units an attribute lands on. When a selected
    /// fixture hands the attribute to its cells, the fan runs across the
    /// cells (in selection order) instead of across the selection.
    pub(crate) fn unit_fan(&self, units: &[FixtureId]) -> Vec<(FixtureId, f32)> {
        let fan = self.programmer.fan_positions();
        if units.iter().all(|u| fan.iter().any(|(f, _)| f == u)) {
            return fan.into_iter().filter(|(f, _)| units.contains(f)).collect();
        }
        let p = &self.programmer;
        if p.grid.is_empty() {
            let pos = p.matricks.positions(units.len());
            return units.iter().copied().zip(pos).collect();
        }
        // Arranged by hand: each fixture's grid cell widens into its cells
        // (like Down), so fixtures on one X line fan alike.
        let at: BTreeMap<FixtureId, (i32, i32, i32)> =
            p.selection.iter().copied().zip(p.grid_cells()).collect();
        let mut seen: BTreeMap<FixtureId, i32> = BTreeMap::new();
        let inside: Vec<((i32, i32, i32), i32)> = units
            .iter()
            .map(|u| {
                let own = if at.contains_key(u) { *u } else { u.main() };
                let k = seen.entry(own).or_default();
                *k += 1;
                (at.get(&own).copied().unwrap_or_default(), *k - 1)
            })
            .collect();
        let room = seen.values().copied().max().unwrap_or(1);
        let cells: Vec<(i32, i32, i32)> = inside
            .into_iter()
            .map(|((x, y, z), k)| (x * room + k, y, z))
            .collect();
        let pos = p.matricks.positions_of(&p.matricks.units(&cells));
        units.iter().copied().zip(pos).collect()
    }

    fn put_value(&mut self, id: FixtureId, attr: &Attribute, v: f32) {
        self.put_value_only(id, attr, v);
    }

    /// MA3: a static value on an attribute a programmer phaser moves
    /// replaces the phaser's absolute layer there (relative offsets keep
    /// running on top). `show` is needed to read preset phasers.
    fn stomp_by_value(&mut self, show: &Show, ids: &[FixtureId], attr: &Attribute) {
        if !self
            .programmer
            .lines
            .iter()
            .chain(&self.programmer.inactive_lines)
            .any(|l| l.phaser(show).is_some())
        {
            return;
        }
        let set: BTreeSet<FixtureId> = ids.iter().flat_map(|i| [*i, i.main()]).collect();
        let statics = self.strip_phasers(show, &|f| set.contains(&f), &|a| a == attr, true);
        let values = &mut self.programmer.values;
        for (id, a, v) in statics {
            values.entry(id).or_default().entry(a).or_insert(v);
        }
    }

    pub(crate) fn put_value_only(&mut self, id: FixtureId, attr: &Attribute, v: f32) {
        let p = &mut self.programmer;
        p.fresh = true;
        p.values.entry(id).or_default().insert(attr.clone(), v);
        if let Some(inactive) = p.inactive_values.get_mut(&id) {
            inactive.remove(attr);
            if inactive.is_empty() {
                p.inactive_values.remove(&id);
            }
        }
    }

    /// Sets an attribute on every selected fixture that has it.
    pub fn set_attribute(
        &mut self,
        show: &Show,
        attr: Attribute,
        v: f32,
    ) -> Result<(), StateError> {
        let v = clamp01(v);
        let all = self.selected_with(show, &attr)?;
        let (steps, ids) = self.split_steps(show, &all, &attr);
        let writes: Vec<_> = steps
            .iter()
            .map(|u| (*u, attr.clone(), crate::steps::StepWrite::Set(v)))
            .collect();
        self.write_steps(show, &writes, self.last_now)?;
        for id in &ids {
            self.put_value(*id, &attr, v);
        }
        self.stomp_by_value(show, &ids, &attr);
        Ok(())
    }

    /// Puts every selected fixture into the channel set `name` of an
    /// attribute (MA3 sMArt): the middle of its own type's range of that
    /// name, so mixed types each get their own value. Fixtures without
    /// that set keep what they have.
    pub fn set_channel_set(
        &mut self,
        show: &Show,
        attr: Attribute,
        name: &str,
    ) -> Result<(), StateError> {
        let all = self.selected_with(show, &attr)?;
        let targets: Vec<(FixtureId, f32)> = all
            .iter()
            .filter_map(|id| {
                let unit = show.unit(*id)?;
                let ch = unit
                    .mode
                    .channels
                    .iter()
                    .find(|c| c.cell == id.cell && c.attribute == attr)?;
                let r = ch.ranges.iter().find(|r| r.name == name)?;
                Some((*id, clamp01((r.from + r.to) / 2.0)))
            })
            .collect();
        let ids: Vec<FixtureId> = targets.iter().map(|(id, _)| *id).collect();
        let (steps, has) = self.split_steps(show, &ids, &attr);
        let mut writes = Vec::new();
        for (id, v) in targets {
            if steps.contains(&id) {
                writes.push((id, attr.clone(), crate::steps::StepWrite::Set(v)));
            } else {
                self.put_value(id, &attr, v);
            }
        }
        self.write_steps(show, &writes, self.last_now)?;
        self.stomp_by_value(show, &has, &attr);
        Ok(())
    }

    /// Fans an attribute from `from` to `to` across the selection by
    /// MAtricks position (`At 0 Thru 100`).
    pub fn fan_attribute(
        &mut self,
        show: &Show,
        attr: Attribute,
        from: f32,
        to: f32,
    ) -> Result<(), StateError> {
        let (from, to) = (clamp01(from), clamp01(to));
        let all = self.selected_with(show, &attr)?;
        let (steps, has) = self.split_steps(show, &all, &attr);
        let mut writes = Vec::new();
        for (id, t) in self.unit_fan(&all) {
            let v = from + (to - from) * t;
            if steps.contains(&id) {
                writes.push((id, attr.clone(), crate::steps::StepWrite::Set(v)));
            } else {
                self.put_value(id, &attr, v);
            }
        }
        self.write_steps(show, &writes, self.last_now)?;
        self.stomp_by_value(show, &has, &attr);
        Ok(())
    }

    /// Color picker: gives every selected unit the colour `hsb` (hue in
    /// degrees, saturation, brightness) on whatever colour attributes it
    /// has (RGB(W), CMY, colour wheels; see [`crate::color::picker_values_for`]).
    /// With `to`, the colour fans from `hsb` to `to` across the selection by
    /// MAtricks / Align position (hue runs through the colours between).
    /// `slot` = a wheel slot picked in the Wheels tab: units with that
    /// wheel take exactly that slot, the others its colour.
    /// Values land where the encoders write: the programmer, or the
    /// current step at step 2+.
    #[allow(clippy::too_many_arguments)]
    pub fn set_color(
        &mut self,
        show: &Show,
        hsb: [f32; 3],
        to: Option<[f32; 3]>,
        quality: f32,
        wheels: crate::color::WheelMix,
        slot: Option<(Attribute, f32)>,
    ) -> Result<(), StateError> {
        use crate::color::{hsb_rgb, picker_values_for};
        let sel = self.programmer.active_selection();
        if sel.is_empty() {
            return Err(StateError::NoSelection);
        }
        // Units that carry colour: the fixture itself, else its cells.
        let mut units = Vec::new();
        for a in [
            Attribute::ColorR,
            Attribute::ColorG,
            Attribute::ColorB,
            Attribute::ColorWheel,
            Attribute::Other("ColorSub_C".into()),
            Attribute::Other("ColorSub_M".into()),
            Attribute::Other("ColorSub_Y".into()),
            Attribute::Other("Color2".into()),
        ] {
            for u in show.expand(&sel, &a) {
                if !units.contains(&u) {
                    units.push(u);
                }
            }
        }
        // Keep selection order (expand ran per attribute).
        let order = |u: &FixtureId| {
            sel.iter()
                .position(|s| *s == *u || *s == u.main())
                .unwrap_or(usize::MAX)
        };
        units.sort_by_key(|u| (order(u), u.cell));
        let fan: Vec<f32> = match to {
            Some(_) => {
                let f = self.unit_fan(&units);
                units
                    .iter()
                    .map(|u| {
                        f.iter()
                            .find(|(x, _)| x == u)
                            .map(|(_, t)| *t)
                            .unwrap_or(0.0)
                    })
                    .collect()
            }
            None => vec![0.0; units.len()],
        };
        let mut per_attr: Vec<(Attribute, Vec<(FixtureId, f32)>)> = Vec::new();
        for (u, t) in units.iter().zip(fan) {
            let Some(unit) = show.unit(*u) else { continue };
            let c = match to {
                Some(b) => [0, 1, 2].map(|i| hsb[i] + (b[i] - hsb[i]) * t),
                None => hsb,
            };
            let vals = match &slot {
                Some((a, v)) if unit.has(a) => vec![(a.clone(), *v)],
                _ => picker_values_for(hsb_rgb(c), unit.mode, u.cell, quality, wheels),
            };
            for (a, v) in vals {
                match per_attr.iter_mut().find(|(x, _)| *x == a) {
                    Some((_, l)) => l.push((*u, clamp01(v))),
                    None => per_attr.push((a, vec![(*u, clamp01(v))])),
                }
            }
        }
        let mut writes = Vec::new();
        for (a, list) in &per_attr {
            let ids: Vec<FixtureId> = list.iter().map(|(u, _)| *u).collect();
            let (steps, plain) = self.split_steps(show, &ids, a);
            for (u, v) in list {
                if steps.contains(u) {
                    writes.push((*u, a.clone(), crate::steps::StepWrite::Set(*v)));
                } else {
                    self.put_value(*u, a, *v);
                }
            }
            self.stomp_by_value(show, &plain, a);
        }
        self.write_steps(show, &writes, self.last_now)?;
        Ok(())
    }

    /// MA3: Align stays on until another attribute is adjusted. Called when
    /// an encoder turns `attr`; `linked` = the attributes the same turn
    /// moves (Link Values), which count as one.
    pub fn align_turn(&mut self, attr: &Attribute, linked: &[Attribute]) {
        let p = &mut self.programmer;
        if p.matricks.align == crate::matricks::Align::Off {
            return;
        }
        match &p.align_on {
            None => p.align_on = Some(attr.clone()),
            Some(on) if on == attr || linked.contains(on) => {}
            Some(_) => {
                p.matricks.align = crate::matricks::Align::Off;
                p.align_on = None;
            }
        }
    }

    /// Moves an attribute by `delta` on every selected fixture (encoders).
    /// Each fixture starts from its programmer value, else from what it
    /// outputs now (`current`, the last rendered values), else its default.
    pub fn nudge_attribute(
        &mut self,
        show: &Show,
        attr: Attribute,
        delta: f32,
        current: &crate::render::FixtureValues,
    ) -> Result<(), StateError> {
        let delta = if delta.is_finite() { delta } else { 0.0 };
        let mut m = self.programmer.matricks;
        let units = self.selected_with(show, &attr)?;
        let fan = self.unit_fan(&units);
        // Align that would leave every fixture still (one fixture, a
        // single Next step, Centre on two) is ignored.
        // A single fixture (one Next step) has nothing to align against.
        if fan.len() <= 1 || fan.iter().all(|(_, t)| m.align_weight(*t) == 0.0) {
            m.align = crate::matricks::Align::Off;
        }
        let (steps, statics) = self.split_steps(show, &units, &attr);
        let mut writes = Vec::new();
        for &id in &units {
            let t = fan
                .iter()
                .find(|(f, _)| *f == id)
                .map(|(_, t)| *t)
                .unwrap_or(0.0);
            let delta = delta * m.align_weight(t);
            if steps.contains(&id) {
                writes.push((id, attr.clone(), crate::steps::StepWrite::Nudge(delta)));
                continue;
            }
            let p = &self.programmer;
            let base = p
                .values
                .get(&id)
                .and_then(|v| v.get(&attr))
                .or_else(|| p.inactive_values.get(&id).and_then(|v| v.get(&attr)))
                .or_else(|| current.get(&id).and_then(|v| v.get(&attr)))
                .copied()
                .unwrap_or_else(|| show.unit(id).map(|u| u.default(&attr)).unwrap_or(0.0));
            self.put_value(id, &attr, clamp01(base + delta));
        }
        self.write_steps(show, &writes, self.last_now)?;
        self.stomp_by_value(show, &statics, &attr);
        Ok(())
    }

    /// Puts a called preset or phaser into the programmer. MA3: the last
    /// call wins, so the static values the line gives replace the hand
    /// values there. That keeps `values` newer than every line that gives
    /// the same key, which is why they sit on top. A hand value under
    /// something moving stays: it is what a relative phaser moves around.
    fn call_line(&mut self, show: &Show, line: CueLine) {
        let p = &mut self.programmer;
        for (id, a, _) in crate::render::line_values(show, &line) {
            for values in [&mut p.values, &mut p.inactive_values] {
                if let Some(vals) = values.get_mut(&id) {
                    vals.remove(&a);
                    if vals.is_empty() {
                        values.remove(&id);
                    }
                }
            }
        }
        p.lines.push(line);
    }

    /// A line that calls a static preset; a range takes the places the
    /// selection's MAtricks and grid give its fixtures, like a phaser.
    pub(crate) fn preset_line(&self, show: &Show, target: Target, preset: PresetId) -> CueLine {
        let mut l = CueLine::new(target, LineContent::Preset(preset));
        if l.range(show).is_some() {
            let on: BTreeSet<FixtureId> = show.line_targets(&l).into_iter().collect();
            l.spread = self.programmer.phaser_slots();
            l.spread.retain(|f, _| on.contains(f));
        }
        l
    }

    /// Applies a preset to the selection as recipe lines: one per selected
    /// group, one for loose fixtures.
    pub fn apply_preset(&mut self, show: &Show, preset: PresetId) -> Result<(), StateError> {
        self.apply_preset_at(show, preset, 0.0)
    }

    /// [`Self::apply_preset`] at engine time `now`: a preset that holds a
    /// phaser runs it like [`Self::apply_phaser`] (spread by MAtricks,
    /// rippling in from `now`, replacing phasers on the same attributes).
    pub fn apply_preset_at(
        &mut self,
        show: &Show,
        preset: PresetId,
        now: f64,
    ) -> Result<(), StateError> {
        let pr = show
            .preset(preset)
            .ok_or(StateError::Unknown("preset", preset))?;
        if self.programmer.selection.is_empty() {
            return Err(StateError::NoSelection);
        }
        if pr.phaser().is_some() {
            return self.place_phaser(show, LineContent::Preset(preset), now);
        }
        // MA3: a preset with nothing for the selection (selective data for
        // other fixtures, another fixture type) can't be called on it.
        if !pr.fits(show, &self.programmer.selection) {
            return Err(StateError::PresetNotForSelection(pr.address()));
        }
        // Step 2 and later: the preset's values go into the step.
        if self.preset_into_steps(show, preset, now)? {
            return Ok(());
        }
        let kind = pr.kind;
        // MA3: a static preset replaces the absolute layer of programmer
        // phasers on its attributes for the selected fixtures.
        let attrs: BTreeSet<Attribute> = pr.attributes();
        if !attrs.is_empty() {
            let ids: BTreeSet<FixtureId> = self
                .programmer
                .targets()
                .iter()
                .flat_map(|t| show.resolve_target(t))
                .flat_map(|f| [f, f.main()])
                .collect();
            if self
                .programmer
                .lines
                .iter()
                .chain(&self.programmer.inactive_lines)
                .any(|l| l.phaser(show).is_some())
            {
                let statics =
                    self.strip_phasers(show, &|f| ids.contains(&f), &|a| attrs.contains(a), true);
                for (id, a, v) in statics {
                    if !attrs.contains(&a) {
                        self.programmer
                            .values
                            .entry(id)
                            .or_default()
                            .entry(a)
                            .or_insert(v);
                    }
                }
            }
        }
        self.programmer.fresh = true;
        for target in self.programmer.targets() {
            // A preset of the same kind on the same target replaces the old one.
            let same_kind = |l: &CueLine| {
                l.target == target
                    && matches!(&l.content, LineContent::Preset(p) if show.preset(*p).map(|p| p.kind) == Some(kind))
            };
            self.programmer.lines.retain(|l| !same_kind(l));
            self.programmer.inactive_lines.retain(|l| !same_kind(l));
            let line = self.preset_line(show, target, preset);
            self.call_line(show, line);
        }
        Ok(())
    }

    /// Runs a phaser built in the programmer on the selection: one line
    /// per target holding the phaser itself (MA3: a phaser is values that
    /// move; Store puts it into a preset or a cue). A phaser with id 0 gets
    /// the next free programmer id; one with the id of a phaser already in
    /// the programmer replaces it there (the editor's live edits).
    pub fn apply_phaser(
        &mut self,
        show: &Show,
        mut phaser: Phaser,
        now: f64,
    ) -> Result<PhaserId, StateError> {
        if self.programmer.selection.is_empty() {
            return Err(StateError::NoSelection);
        }
        if phaser.id == 0 {
            phaser.id = self.programmer.next_phaser_id();
        }
        phaser.legacy_ref = false;
        show.reshape(&mut phaser);
        let id = phaser.id;
        self.place_phaser(show, LineContent::Phaser(Box::new(phaser)), now)?;
        Ok(id)
    }

    /// Takes attributes out of programmer phaser lines on some fixtures:
    /// `hit` picks the fixtures, `keep` the attributes. `abs_only` takes
    /// only the absolute layer (a static value replaces it; a relative
    /// offset keeps running on top, MA3). Lines split so other fixtures
    /// keep the whole phaser. Returns the static values of preset lines
    /// that were taken apart, for the caller to keep.
    pub(crate) fn strip_phasers(
        &mut self,
        show: &Show,
        hit: &dyn Fn(FixtureId) -> bool,
        keep: &dyn Fn(&Attribute) -> bool,
        abs_only: bool,
    ) -> Vec<(FixtureId, Attribute, f32)> {
        let mut next_id = self.programmer.next_phaser_id();
        let mut statics = Vec::new();
        let mut moved: Vec<(String, String)> = Vec::new();
        for inactive in [false, true] {
            let lines = if inactive {
                &mut self.programmer.inactive_lines
            } else {
                &mut self.programmer.lines
            };
            let old = std::mem::take(lines);
            let mut out = Vec::with_capacity(old.len());
            for line in old {
                let Some(p) = line.phaser(show).cloned() else {
                    out.push(line);
                    continue;
                };
                let rel_mode = p.mode == crate::model::PhaserMode::Relative;
                let touches = crate::phaser::attributes(&p).iter().any(|a| {
                    keep(a) && (!abs_only || (!rel_mode && crate::phaser::has_absolute(&p, a)))
                });
                let targets = show.line_targets(&line);
                let (on, off): (Vec<FixtureId>, Vec<FixtureId>) =
                    targets.iter().copied().partition(|f| hit(*f));
                if on.is_empty() || !touches {
                    out.push(line);
                    continue;
                }
                let split = !off.is_empty();
                if split {
                    let mut rest = line.clone();
                    rest.target = Target::Fixtures(off);
                    out.push(rest);
                }
                let is_preset = matches!(line.content, LineContent::Preset(_));
                // A preset's own static values stay with these fixtures.
                if is_preset {
                    let mut mine = line.clone();
                    mine.target = Target::Fixtures(on.clone());
                    statics.extend(crate::render::line_values(show, &mine));
                }
                let mut left = p;
                for st in &mut left.steps {
                    if !(abs_only && rel_mode) {
                        st.values.retain(|a, _| !keep(a));
                        for v in st.types.values_mut().chain(st.fixtures.values_mut()) {
                            v.retain(|a, _| !keep(a));
                        }
                        st.types.retain(|_, v| !v.is_empty());
                        st.fixtures.retain(|_, v| !v.is_empty());
                    }
                    if !abs_only {
                        st.relative.retain(|a, _| !keep(a));
                    }
                }
                if !crate::phaser::attributes(&left).is_empty() {
                    // What is left is a different phaser from the one the
                    // other fixtures keep (or from the preset): its own id,
                    // so editing one does not write over the other. It
                    // carries on in time where it was.
                    let old_key = phaser_key(&line);
                    if is_preset || split {
                        left.id = next_id;
                        next_id += 1;
                    }
                    let mut mine = line.clone();
                    mine.target = Target::Fixtures(on);
                    mine.content = LineContent::Phaser(Box::new(left));
                    if let (Some(old), Some(new)) = (old_key, phaser_key(&mine)) {
                        if old != new {
                            moved.push((old, new));
                        }
                    }
                    out.push(mine);
                }
            }
            *(if inactive {
                &mut self.programmer.inactive_lines
            } else {
                &mut self.programmer.lines
            }) = out;
        }
        for (old, new) in moved {
            if let Some(t) = self.programmer.phaser_started.get(&old).copied() {
                self.programmer.phaser_started.insert(new.clone(), t);
            }
            let clocks: Vec<(String, ClockMark)> = self
                .phaser_clocks
                .iter()
                .filter_map(|(k, v)| {
                    let rest = k.strip_prefix(old.as_str())?;
                    (rest.is_empty() || rest.starts_with('/')).then(|| (format!("{new}{rest}"), *v))
                })
                .collect();
            self.phaser_clocks.extend(clocks);
        }
        statics
    }

    /// MA3 Stomp: phasers on `fixtures` (None = the selection) stop, and
    /// every attribute they drove holds a static value: step 1's absolute
    /// value (MA3: "the last static value in step 1"), or for a relative
    /// phaser what sits under it (no offset), else the default. The value
    /// lands in the programmer, so it also holds against a playback's
    /// phaser. `attrs` empty = all attributes (else e.g. the Position
    /// feature group). Returns how many unit attributes were stomped.
    pub fn stomp(
        &mut self,
        show: &Show,
        fixtures: Option<Vec<FixtureId>>,
        attrs: &[Attribute],
        now: f64,
    ) -> Result<usize, StateError> {
        let fixtures = fixtures.unwrap_or_else(|| self.programmer.selection.clone());
        if fixtures.is_empty() {
            return Err(StateError::NoSelection);
        }
        let whole: BTreeSet<FixtureId> =
            fixtures.iter().copied().filter(|f| !f.is_cell()).collect();
        let picked: BTreeSet<FixtureId> = fixtures.iter().copied().collect();
        // A fixture takes its cells along; a cell alone only itself.
        let hit = |id: FixtureId| picked.contains(&id) || whole.contains(&id.main());
        let keep = |a: &Attribute| attrs.is_empty() || attrs.contains(a);

        // Unit attributes a running phaser drives on these fixtures.
        let mut stomped: BTreeMap<(FixtureId, Attribute), Option<f32>> = BTreeMap::new();
        for (_, line, _, _) in self.running_phasers(show, now) {
            let Some(p) = line.phaser(show) else { continue };
            let targets = show.line_targets(&line);
            for a in crate::phaser::moving(p).into_iter().filter(|a| keep(a)) {
                for id in show.expand(&targets, &a) {
                    if hit(id) {
                        let Some(u) = show.unit(id) else { continue };
                        let step1 = crate::phaser::unit_first_absolute(
                            p,
                            &a,
                            crate::phaser::UnitKey::of(&u),
                        );
                        stomped.insert((id, a.clone()), step1);
                    }
                }
            }
        }
        if stomped.is_empty() {
            return Ok(0);
        }
        let under = crate::render::resolve_static(show, self, now);

        let statics = self.strip_phasers(show, &hit, &keep, false);
        let values = &mut self.programmer.values;
        for (id, a, v) in statics {
            values.entry(id).or_default().entry(a).or_insert(v);
        }
        for ((id, a), step1) in &stomped {
            let v = step1
                .or_else(|| under.get(id).and_then(|s| s.get(a)).copied())
                .or_else(|| show.unit(*id).map(|u| u.default(a)))
                .unwrap_or(0.0);
            values.entry(*id).or_default().insert(a.clone(), v);
        }
        Ok(stomped.len())
    }

    /// Changes a phaser already in the programmer (same id) wherever it
    /// runs, without restarting it. Returns false if no line holds it.
    /// Programmer phasers follow their shapes again (after a shape changed).
    pub fn reshape(&mut self, show: &Show) {
        let p = &mut self.programmer;
        for l in p.lines.iter_mut().chain(p.inactive_lines.iter_mut()) {
            if let LineContent::Phaser(ph) = &mut l.content {
                show.reshape(ph);
            }
        }
    }

    pub fn edit_programmer_phaser(&mut self, phaser: Phaser) -> bool {
        let p = &mut self.programmer;
        let mut found = false;
        for l in p.lines.iter_mut().chain(p.inactive_lines.iter_mut()) {
            if let LineContent::Phaser(old) = &mut l.content {
                if old.id == phaser.id {
                    let from = old.from_preset;
                    **old = phaser.clone();
                    old.legacy_ref = false;
                    old.from_preset = phaser.from_preset.or(from);
                    found = true;
                }
            }
        }
        found
    }

    /// MA3 Change Phase: per-fixture phase (degrees) on the programmer
    /// phaser lines that hold selected fixtures (`phaser` picks one
    /// programmer phaser by id, else all). Returns how many fixtures changed.
    pub fn phaser_phase(
        &mut self,
        show: &Show,
        op: PhaseOp,
        phaser: Option<PhaserId>,
    ) -> Result<usize, StateError> {
        let fan = self.programmer.fan_positions();
        if fan.is_empty() {
            return Err(StateError::NoSelection);
        }
        let n = fan.len();
        // Distinct fan positions: fixtures in one MAtricks block share one,
        // so Blocks 2 over 8 fixtures spreads over 4 places, not 8.
        let mut ts: Vec<f32> = fan.iter().map(|f| f.1).collect();
        ts.sort_by(|a, b| a.total_cmp(b));
        ts.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        let m = ts.len().max(1);
        // Even spread 0..360 by MAtricks position; the last one stops short
        // of 360 so it does not land on the first.
        let even = |t: f32| 360.0 * t * (m - 1) as f32 / m as f32;
        let mut ordered: Vec<(FixtureId, f32)> = fan.clone();
        ordered.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut count = 0;
        let mx = self.programmer.matricks;
        // One fixture (Next / Prev stepping through the selection, MA3's
        // way to set phases one by one) takes the whole turn.
        let place = |t: f32| match mx.align {
            _ if n <= 1 => 1.0,
            crate::matricks::Align::Off => t * (m - 1) as f32 / m as f32,
            _ => mx.align_weight(t),
        };
        let p = &mut self.programmer;
        // Inactive phasers (after ClearActive) keep their phase unless the
        // editor names one of them.
        let inactive = p.inactive_lines.iter_mut().filter(|_| phaser.is_some());
        for line in p.lines.iter_mut().chain(inactive) {
            let Some(ph) = line.phaser(show).cloned() else {
                continue;
            };
            if phaser.is_some_and(|id| {
                !matches!(&line.content, LineContent::Phaser(b) if b.id == id) || ph.id != id
            }) {
                continue;
            }
            let held: BTreeSet<FixtureId> = show.line_targets(line).into_iter().collect();
            let mine: Vec<(usize, FixtureId, f32)> = ordered
                .iter()
                .enumerate()
                .filter(|(_, (f, _))| held.contains(f) || held.contains(&f.main()))
                .map(|(k, (f, t))| (k, *f, *t))
                .collect();
            let held_list = show.line_targets(line);
            for (_k, f, t) in mine {
                // The phase it runs at now: its own, else its place in
                // the line's spread.
                let cur = line.phase.get(&f).copied();
                let spread = || {
                    let idx = held_list
                        .iter()
                        .position(|x| *x == f || *x == f.main())
                        .unwrap_or(0);
                    let (i, n) = line
                        .spread
                        .get(&f)
                        .or_else(|| line.spread.get(&f.main()))
                        .map(|&(i, n)| (i as usize, n as usize))
                        .unwrap_or_else(|| crate::phaser::spread_slot(&ph, idx, held_list.len()));
                    (crate::phaser::phase_turns((ph.phase_from, ph.phase_to), i, n) * 360.0) as f32
                };
                let v = match op {
                    PhaseOp::Even => Some(even(t)),
                    PhaseOp::Spread { from, to } => Some(from + (to - from) * t),
                    PhaseOp::Reset => None,
                    PhaseOp::Invert => Some(360.0 - cur.unwrap_or_else(|| even(t))),
                    PhaseOp::Nudge(d) => Some(cur.unwrap_or_else(spread) + d),
                    PhaseOp::Fan(d) => Some(cur.unwrap_or_else(spread) + d * place(t)),
                };
                match v {
                    Some(v) if v.is_finite() => {
                        line.phase.insert(f, v.rem_euclid(360.0));
                    }
                    _ => {
                        line.phase.remove(&f);
                    }
                }
                count += 1;
            }
        }
        Ok(count)
    }

    /// Puts a phaser line (own phaser or phaser preset) on every target of
    /// the selection, replacing phasers there that drive one of the same
    /// attributes (a Pan sway does not knock out a dimmer wave).
    fn place_phaser(
        &mut self,
        show: &Show,
        content: LineContent,
        now: f64,
    ) -> Result<(), StateError> {
        let probe = CueLine {
            content: content.clone(),
            ..Default::default()
        };
        let attrs = probe
            .phaser(show)
            .map(crate::phaser::attributes)
            .unwrap_or_default();
        let key = phaser_key(&probe);
        let slots = self.programmer.phaser_slots();
        let stored = match &content {
            LineContent::Preset(id) => show.preset(*id),
            _ => None,
        };
        self.programmer.fresh = true;
        if let Some(k) = &key {
            self.programmer.phaser_started.insert(k.clone(), now);
        }
        // Phasers already on these fixtures give up the attributes the new
        // one drives and keep the rest (a dimmer wave over a Pan/Tilt +
        // Dimmer phaser leaves its Pan/Tilt running).
        let targets = self.programmer.targets();
        let hit: BTreeSet<FixtureId> = targets
            .iter()
            .flat_map(|t| show.resolve_target(t))
            .collect();
        let statics = self.strip_phasers(
            show,
            &|f| hit.contains(&f) || hit.contains(&f.main()),
            &|a| attrs.contains(a),
            false,
        );
        for (id, a, v) in statics {
            self.programmer
                .values
                .entry(id)
                .or_default()
                .entry(a)
                .or_insert(v);
        }
        for target in targets {
            let same = |l: &CueLine| l.target == target && phaser_key(l) == key;
            self.programmer.lines.retain(|l| !same(l));
            self.programmer.inactive_lines.retain(|l| !same(l));
            let ids = show.resolve_target(&target);
            let fixtures: BTreeSet<FixtureId> = ids.iter().copied().collect();
            let mut spread: BTreeMap<FixtureId, (u32, u32)> = slots
                .iter()
                .filter(|(f, _)| fixtures.contains(f))
                .map(|(f, s)| (*f, *s))
                .collect();
            let (mut phase, mut speed) = (BTreeMap::new(), BTreeMap::new());
            // No MAtricks or grid set now: a phaser preset brings the spread
            // it was stored with (MA3: the phase per fixture is in the preset).
            if slots.is_empty() {
                if let Some(p) = stored {
                    let probe = CueLine::new(target.clone(), content.clone());
                    let at = p.place(&ids, &show.line_cells(&probe));
                    (spread, phase, speed) = (at.spread, at.phase, at.speed);
                }
            }
            self.call_line(
                show,
                CueLine {
                    target,
                    content: content.clone(),
                    spread,
                    phase,
                    speed,
                    ..Default::default()
                },
            );
        }
        Ok(())
    }

    /// Phaser lines on stage now, with their source and intensity level.
    /// Take this before a change and hand it to [`Self::end_phasers`] after.
    pub fn running_phasers(
        &self,
        show: &Show,
        now: f64,
    ) -> Vec<(PhaserSource, CueLine, f32, Option<f64>)> {
        let mut out = Vec::new();
        if !self.blind {
            let p = &self.programmer;
            for l in p.inactive_lines.iter().chain(&p.lines) {
                if l.phaser(show).is_some() {
                    let since = phaser_key(l).and_then(|k| p.phaser_started.get(&k).copied());
                    out.push((PhaserSource::Programmer, l.clone(), 1.0, since));
                }
            }
        }
        // Not of sequences fading off: the Off fade takes their phasers out.
        for (id, pb) in self.playbacks.iter().filter(|(_, p)| p.release.is_none()) {
            let Some(seq) = show.sequence(*id) else {
                continue;
            };
            let level = crate::render::sequence_level(show, self, *id, pb, now);
            for l in crate::render::sequence_phaser_lines_now(show, seq, pb) {
                let since = Some(pb.starts.of(&l, *id));
                out.push((PhaserSource::Sequence(*id), l.into_owned(), level, since));
            }
        }
        out
    }

    /// Phaser lines that ran `before` and stopped: those whose phaser
    /// fades or finishes on stop keep showing for a while. A cue change
    /// inside a running sequence is handled by the render (from the cue's
    /// timing), so only lines whose sequence went off count here.
    pub fn end_phasers(
        &mut self,
        show: &Show,
        before: Vec<(PhaserSource, CueLine, f32, Option<f64>)>,
        now: f64,
    ) {
        let after = self.running_phasers(show, now);
        let prog_attrs = |target: &Target| -> BTreeSet<Attribute> {
            after
                .iter()
                .filter(|(s, l, _, _)| *s == PhaserSource::Programmer && &l.target == target)
                .filter_map(|(_, l, _, _)| l.phaser(show))
                .flat_map(crate::phaser::attributes)
                .collect()
        };
        // A line that runs again is no longer ending.
        self.ending_phasers.retain(|e| {
            !after
                .iter()
                .any(|(_, l, _, _)| same_phaser_line(l, &e.line))
        });
        for (src, line, level, started) in before {
            let still = match src {
                PhaserSource::Programmer => after
                    .iter()
                    .any(|(s, l, _, _)| *s == src && same_phaser_line(l, &line)),
                PhaserSource::Sequence(id) => self.playbacks.contains_key(&id),
            };
            if still {
                continue;
            }
            let Some(p) = line.phaser(show) else { continue };
            if p.on_stop == OnStop::Snap {
                continue;
            }
            // Sequence off (Off, Temp or Flash release, Solo, exclusive
            // group): MA3 takes phasers out with the sequence's Off time,
            // which the release fade already gave them. A second fade over
            // Stop fade looked like an off fade nobody had set.
            if matches!(src, PhaserSource::Sequence(_)) && p.on_stop == OnStop::Fade {
                continue;
            }
            // Replaced in the programmer by a phaser on the same attributes.
            if src == PhaserSource::Programmer {
                let taken = prog_attrs(&line.target);
                if crate::phaser::attributes(p)
                    .iter()
                    .any(|a| taken.contains(a))
                {
                    continue;
                }
            }
            self.ending_phasers
                .retain(|e| !same_phaser_line(&e.line, &line));
            self.ending_phasers.push(EndingPhaser {
                line,
                stopped_at: now,
                level,
                started,
                seq: match src {
                    PhaserSource::Sequence(id) => Some(id),
                    PhaserSource::Programmer => None,
                },
            });
        }
    }

    /// MA3's three-step Clear: first the selection, then the active values
    /// (they stay in the programmer as inactive), then everything.
    pub fn clear_programmer(&mut self) {
        if !self.programmer.selection.is_empty() {
            self.clear_selection();
        } else if !self.programmer.is_empty() {
            self.clear_active();
        } else {
            self.clear_all();
        }
    }

    /// Clears the selection, its grid and its MAtricks, as MA3's Clear does.
    pub fn clear_selection(&mut self) {
        self.programmer.sources.clear();
        self.programmer.matricks = Matricks::default();
        self.programmer.cursor_to = None;
        self.programmer.start_grid();
        self.programmer.up.clear();
        self.rebuild_selection(None);
    }

    /// MA3 feature group tapped twice, again: the selection's plain active
    /// values of `attrs` leave the programmer (recipe lines stay).
    pub fn remove_values(&mut self, show: &Show, attrs: &[Attribute]) {
        let sel: BTreeSet<FixtureId> = self
            .programmer
            .active_selection()
            .into_iter()
            .flat_map(|f| show.with_cells(f))
            .collect();
        let p = &mut self.programmer;
        p.values.retain(|id, vals| {
            if sel.contains(id) {
                vals.retain(|a, _| !attrs.contains(a));
            }
            !vals.is_empty()
        });
    }

    /// Active values become inactive: still output, no longer stored.
    pub fn clear_active(&mut self) {
        let p = &mut self.programmer;
        for l in p.lines.drain(..) {
            p.inactive_lines.retain(|x| x != &l);
            p.inactive_lines.push(l);
        }
        for (id, vals) in std::mem::take(&mut p.values) {
            p.inactive_values.entry(id).or_default().extend(vals);
        }
        // Individual fades / delays belong to the values that were active
        // (MA3: Store after ClearActive does not take them along).
        p.timing.clear();
        // Nothing active is left to step through.
        p.phaser_step = 0;
        p.all_steps = false;
    }

    pub fn clear_all(&mut self) {
        let cursor_mode = self.programmer.cursor_mode;
        let sync_off = self.programmer.sync_off;
        let single_step = self.programmer.single_step;
        let feature = self.programmer.feature.take();
        let preset_pool = self.programmer.preset_pool.take();
        self.programmer = Programmer {
            cursor_mode,
            sync_off,
            single_step,
            feature,
            preset_pool,
            ..Programmer::default()
        };
    }

    /// Turns the active programmer into cue lines: called presets, then
    /// values lines (one per set of fixtures with the same values), then
    /// phasers. In a cue a later static line stops a phaser, and in the
    /// programmer the phasers run on top of its static values, so they go
    /// last for the cue to look like the stage.
    pub fn programmer_as_lines(&self, show: &Show) -> Vec<CueLine> {
        // MAtricks layers go in as each fixture's phase, speed and timing.
        let mut lines = self.programmer.lines_with_layers(show).into_owned();
        // A phaser on a group keeps the MAtricks it was spread with as line
        // MAtricks (MA3 recipe), so the spread follows later group changes.
        // Only when the group was the whole selection and sat in the grid
        // as it was stored, so the live spread is the same as the one set up.
        let p = &self.programmer;
        if !p.matricks.is_off() {
            for l in &mut lines {
                if matches!(l.target, Target::Group(_))
                    && (l.phaser(show).is_some() || l.range(show).is_some())
                    && l.matricks.is_none()
                    && show.line_targets(l) == p.selection
                    && p.matricks.places(&show.line_cells(l)) == p.places()
                {
                    l.matricks = Some(crate::recipe::LineMatricks {
                        matricks: p.matricks,
                        ..Default::default()
                    });
                    l.spread.clear();
                }
            }
        }
        // A phaser preset with MAtricks that sits where these put it stays
        // free to follow them.
        for l in &mut lines {
            if l.preset_matricks(show).is_none() {
                continue;
            }
            let LineContent::Preset(id) = l.content else {
                continue;
            };
            let at = show
                .preset(id)
                .map(|p| p.place(&show.line_targets(l), &show.line_cells(l)));
            if at.is_some_and(|at| {
                (at.spread, at.phase, at.speed)
                    == (l.spread.clone(), l.phase.clone(), l.speed.clone())
            }) {
                l.spread.clear();
                l.phase.clear();
                l.speed.clear();
            }
        }
        // A range that sits where it would sit anyway follows its group.
        for l in lines.iter_mut().filter(|l| !l.spread.is_empty()) {
            if l.range(show).is_some() {
                let ids = show.line_targets(l);
                let mut free = l.clone();
                free.spread.clear();
                if free.range_places(show, &ids) == l.range_places(show, &ids) {
                    *l = free;
                }
            }
        }
        // A phaser cooked from a preset is stored as its own phaser: the
        // preset link only tells Update where it came from.
        for l in &mut lines {
            if let LineContent::Phaser(ph) = &mut l.content {
                ph.from_preset = None;
            }
        }
        // Fixtures with the same hand values share one line, so "Group 1 At
        // 100" stores as one line (Fixture 1 Thru 10, Dimmer 100), not ten.
        let mut shared: Vec<(Vec<FixtureId>, &AttributeValues)> = Vec::new();
        for (id, vals) in &self.programmer.values {
            match shared.iter_mut().find(|(_, v)| *v == vals) {
                Some((ids, _)) => ids.push(*id),
                None => shared.push((vec![*id], vals)),
            }
        }
        for (ids, vals) in shared {
            lines.push(CueLine {
                target: Target::Fixtures(ids),
                content: LineContent::Values(vals.clone()),
                fade: None,
                delay: None,
                ..Default::default()
            });
        }
        lines.sort_by_key(|l| l.phaser(show).is_some());
        // Individual fade / delay go into the lines of the fixtures they
        // belong to (a fixture's timing also covers its cells).
        let timing = &self.programmer.timing_with_layers();
        if !timing.is_empty() {
            for l in &mut lines {
                let ids: BTreeSet<FixtureId> = show
                    .resolve_target(&l.target)
                    .into_iter()
                    .map(|f| f.main())
                    .collect();
                l.timing = timing
                    .iter()
                    .filter(|(f, _)| ids.contains(&f.main()))
                    .map(|(f, t)| (*f, *t))
                    .collect();
            }
        }
        lines
    }

    // ---- programming commands --------------------------------------------

    /// MA3 Release: the selection's values (all, or just `attrs`) leave the
    /// programmer and a Release takes their place, so the playbacks (or the
    /// defaults) show through and Store writes a Release into the cue.
    /// MA3 At Default: every selected unit gets its default values (its
    /// own, from Store Default, else the fixture type's) in the
    /// programmer. `attrs` empty = all its attributes.
    pub fn at_default(&mut self, show: &Show, attrs: Vec<Attribute>) -> Result<(), StateError> {
        if self.programmer.selection.is_empty() {
            return Err(StateError::NoSelection);
        }
        let units: Vec<FixtureId> = self
            .programmer
            .active_selection()
            .into_iter()
            .flat_map(|f| show.with_cells(f))
            .collect();
        let mut by_attr: BTreeMap<Attribute, Vec<FixtureId>> = BTreeMap::new();
        for id in units {
            let Some(u) = show.unit(id) else { continue };
            for a in u.attributes() {
                if attrs.is_empty() || attrs.contains(&a) {
                    self.put_value(id, &a, u.default(&a));
                    by_attr.entry(a).or_default().push(id);
                }
            }
        }
        for (a, ids) in by_attr {
            self.stomp_by_value(show, &ids, &a);
        }
        Ok(())
    }

    /// What MA3 Store Default takes: the selection's active programmer
    /// values, per unit: typed values and what its lines give (presets
    /// called into the programmer, MAtricks-spread values), plus the preset
    /// each value came from (typed values have none).
    #[allow(clippy::type_complexity)]
    pub fn default_values(
        &self,
        show: &Show,
    ) -> (
        BTreeMap<FixtureId, AttributeValues>,
        BTreeMap<FixtureId, BTreeMap<Attribute, PresetId>>,
    ) {
        let units: BTreeSet<FixtureId> = self
            .programmer
            .active_selection()
            .into_iter()
            .flat_map(|f| show.with_cells(f))
            .collect();
        let mut out: BTreeMap<FixtureId, AttributeValues> = BTreeMap::new();
        let mut links: BTreeMap<FixtureId, BTreeMap<Attribute, PresetId>> = BTreeMap::new();
        for l in &self.programmer.lines {
            let preset = match l.content {
                LineContent::Preset(p) => Some(p),
                _ => None,
            };
            for (f, a, v) in crate::render::line_values(show, l) {
                if units.contains(&f) {
                    match preset {
                        Some(p) => links.entry(f).or_default().insert(a.clone(), p),
                        None => links.entry(f).or_default().remove(&a),
                    };
                    out.entry(f).or_default().insert(a, v);
                }
            }
        }
        for (f, vals) in &self.programmer.values {
            if units.contains(f) {
                for (a, v) in vals {
                    links.entry(*f).or_default().remove(a);
                    out.entry(*f).or_default().insert(a.clone(), *v);
                }
            }
        }
        out.retain(|_, v| !v.is_empty());
        links.retain(|_, v| !v.is_empty());
        (out, links)
    }

    pub fn release(&mut self, show: &Show, attrs: Vec<Attribute>) -> Result<(), StateError> {
        if self.programmer.selection.is_empty() {
            return Err(StateError::NoSelection);
        }
        let units: BTreeSet<FixtureId> = self
            .programmer
            .active_selection()
            .into_iter()
            .flat_map(|f| show.with_cells(f))
            .collect();
        let hit = |a: &Attribute| attrs.is_empty() || attrs.contains(a);
        let p = &mut self.programmer;
        for (f, vals) in p.values.iter_mut().chain(p.inactive_values.iter_mut()) {
            if units.contains(f) {
                vals.retain(|a, _| !hit(a));
            }
        }
        p.values.retain(|_, v| !v.is_empty());
        p.inactive_values.retain(|_, v| !v.is_empty());
        // Phasers there stop too; what a phaser preset held on other
        // attributes stays.
        for (id, a, v) in self.strip_phasers(show, &|f| units.contains(&f), &hit, false) {
            if !hit(&a) {
                let vals = self.programmer.values.entry(id).or_default();
                vals.entry(a).or_insert(v);
            }
        }
        let p = &mut self.programmer;
        let targets = p.targets();
        for target in targets {
            if attrs.is_empty() {
                // Everything on this target goes, recipes included.
                p.lines.retain(|l| l.target != target);
                p.inactive_lines.retain(|l| l.target != target);
            }
            let line = CueLine::new(target, LineContent::Release(attrs.clone()));
            p.lines.retain(|l| l != &line);
            p.lines.push(line);
        }
        p.fresh = true;
        Ok(())
    }

    /// MA3 Invert: the fixtures of the selected groups (all fixtures when
    /// no group is selected) that are not selected now.
    pub fn invert_selection(&mut self, show: &Show) {
        let p = &self.programmer;
        let groups: Vec<SelectionSource> = p
            .sources
            .iter()
            .filter(|s| matches!(s, SelectionSource::Group(_)))
            .copied()
            .collect();
        let pool: Vec<FixtureId> = if groups.is_empty() {
            show.fixtures.iter().map(|f| f.id).collect()
        } else {
            flatten(show, &groups)
        };
        let now: BTreeSet<FixtureId> = p.selection.iter().copied().collect();
        let inverted = pool.into_iter().filter(|f| !now.contains(f)).collect();
        self.programmer.fresh = false;
        self.select_fixtures(show, inverted, SelectMode::Replace);
    }

    /// `Fade 3` / `Fade 0 Thru 3` (or Delay) on the command line: the
    /// active selection's individual fade (or delay), fanned from `from` to
    /// `to` by MAtricks position. No `from` removes it.
    pub fn set_timing(
        &mut self,
        delay: bool,
        from: Option<f32>,
        to: Option<f32>,
    ) -> Result<(), StateError> {
        let positions = self.programmer.fan_positions();
        if positions.is_empty() {
            return Err(StateError::NoSelection);
        }
        let Some(a) = from else {
            self.clear_timing(delay);
            return Ok(());
        };
        let ok = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 600.0)
            } else {
                0.0
            }
        };
        let (a, b) = (ok(a), to.map(ok).unwrap_or(ok(a)));
        for (id, t) in positions {
            let e = self.programmer.timing.entry(id).or_default();
            let slot = if delay { &mut e.delay } else { &mut e.fade };
            *slot = Some(((a + (b - a) * t) * 1000.0).round() / 1000.0);
        }
        Ok(())
    }

    /// MA3's Fade / Delay encoder layers: moves the fade (`delay = false`)
    /// or delay of the active selection by `delta` seconds. `fan` adds
    /// `delta` times each fixture's MAtricks fan position instead (first
    /// fixture 0, last the full delta), so the line ripples; else Align
    /// weights the turn as for attributes.
    pub fn nudge_timing(&mut self, delay: bool, delta: f32, fan: bool) -> Result<(), StateError> {
        let delta = if delta.is_finite() { delta } else { 0.0 };
        let positions = self.programmer.fan_positions();
        if positions.is_empty() {
            return Err(StateError::NoSelection);
        }
        let mut m = self.programmer.matricks;
        if !fan
            && (positions.len() <= 1 || positions.iter().all(|(_, t)| m.align_weight(*t) == 0.0))
        {
            m.align = crate::matricks::Align::Off;
        }
        for (id, t) in positions {
            let d = if fan {
                delta * t
            } else {
                delta * m.align_weight(t)
            };
            let e = self.programmer.timing.entry(id).or_default();
            let slot = if delay { &mut e.delay } else { &mut e.fade };
            let v = (slot.unwrap_or(0.0) + d).clamp(0.0, 600.0);
            *slot = Some((v * 1000.0).round() / 1000.0);
        }
        Ok(())
    }

    /// Clears the individual fade (`delay = false`) or delay of the active
    /// selection.
    pub fn clear_timing(&mut self, delay: bool) {
        let p = &mut self.programmer;
        for id in p.active_selection() {
            if let Some(e) = p.timing.get_mut(&id) {
                if delay {
                    e.delay = None
                } else {
                    e.fade = None
                }
                if e.fade.is_none() && e.delay.is_none() {
                    p.timing.remove(&id);
                }
            }
        }
    }

    // ---- programmer modes ----------------------------------------------

    /// Static values the programmer puts on stage right now (empty in
    /// Blind): what a programmer fade fades between.
    pub fn programmer_on_stage(&self, show: &Show) -> BTreeMap<(FixtureId, Attribute), f32> {
        let mut out = BTreeMap::new();
        if self.blind {
            return out;
        }
        let p = &self.programmer;
        for (lines, values) in [
            (&p.inactive_lines, &p.inactive_values),
            (&p.lines, &p.values),
        ] {
            for l in lines {
                for (f, a, v) in crate::render::line_values(show, l) {
                    out.insert((f, a), v);
                }
            }
            for (f, vals) in values {
                for (a, v) in vals {
                    out.insert((*f, a.clone()), *v);
                }
            }
        }
        out
    }

    /// Starts programmer fades for everything that changed on stage since
    /// `before` (from [`Self::programmer_on_stage`]), from what the stage
    /// showed (`current`, the last frame). A preset just `called` brings
    /// the fade and delay of its MAtricks for the fixtures it is on.
    pub fn start_programmer_fade(
        &mut self,
        show: &Show,
        before: &BTreeMap<(FixtureId, Attribute), f32>,
        current: &crate::render::FixtureValues,
        now: f64,
        called: Option<PresetId>,
    ) {
        let time = self.programmer_fade.max(0.0); // also NaN → 0
        let mut own = BTreeMap::new();
        for l in &self.programmer.lines {
            if called.is_none_or(|id| l.content != LineContent::Preset(id)) {
                continue;
            }
            let live = l.live(show);
            for (f, a, _) in crate::render::line_values(show, l) {
                own.insert((f, a), live.timing_of(f, (time, 0.0)));
            }
        }
        let after = self.programmer_on_stage(show);
        let keys: BTreeSet<&(FixtureId, Attribute)> = before.keys().chain(after.keys()).collect();
        for k in keys {
            if before.get(k) == after.get(k) {
                continue;
            }
            let from = current
                .get(&k.0)
                .and_then(|v| v.get(&k.1))
                .copied()
                .or_else(|| channel_default(show, k.0, &k.1));
            let (fade, delay) = own.get(k).copied().unwrap_or((time, 0.0));
            if fade + delay <= 0.0 {
                self.transitions.remove(k);
            } else if let Some(from) = from {
                self.transitions.insert(
                    k.clone(),
                    Transition {
                        from,
                        started_at: now + delay as f64,
                        fade,
                    },
                );
            }
        }
    }

    /// The state the blind frame renders: programmer shown, the preview
    /// cue (if any) sitting fully faded in on its sequence, no highlight.
    pub fn blind_state(&self, show: &Show) -> EngineState {
        let mut st = self.clone();
        st.blind = false;
        st.highlight = false;
        st.transitions.clear();
        if let Some(pv) = self.preview {
            if let Some(idx) = show
                .sequence(pv.sequence)
                .and_then(|s| s.cues.iter().position(|c| c.number == pv.cue))
            {
                st.trigger_counter += 1;
                st.playbacks.insert(
                    pv.sequence,
                    Playback {
                        cue: idx,
                        from_cue: None,
                        started_at: f64::NEG_INFINITY,
                        trigger_order: st.trigger_counter,
                        paused_at: None,
                        release: None,
                        flash: false,
                        temporary: false,
                        rate: 1.0,
                        manual: None,
                        from_values: None,
                        release_to: BTreeMap::new(),
                        key_order: BTreeMap::new(),
                        starts: PhaserStarts::default(),
                        from_starts: PhaserStarts::default(),
                        taken: Vec::new(),
                    },
                );
            }
        }
        st
    }

    /// MA3 Edit Cue: the cue's own lines replace the programmer (selection
    /// kept). Recipe lines stay lines; stored values become hand values.
    pub fn load_cue(
        &mut self,
        show: &Show,
        seq: SequenceId,
        number: f64,
    ) -> Result<(), StateError> {
        let s = show
            .sequence(seq)
            .ok_or(StateError::Unknown("sequence", seq))?;
        let cue = s
            .cues
            .iter()
            .find(|c| c.number == number)
            .ok_or(StateError::NoCue(number, "edit"))?;
        let p = &mut self.programmer;
        p.lines.clear();
        p.values.clear();
        p.inactive_lines.clear();
        p.inactive_values.clear();
        p.timing.clear();
        for l in &cue.lines {
            for (f, t) in &l.timing {
                p.timing.insert(*f, *t);
            }
            match &l.content {
                LineContent::Values(_) => {
                    for (f, a, v) in crate::render::line_values(show, l) {
                        p.values.entry(f).or_default().insert(a, v);
                    }
                }
                _ => p.lines.push(l.clone()),
            }
        }
        Ok(())
    }

    // ---- executor keys -------------------------------------------------

    /// A press (`pressed = true`) or release of an executor key. What it
    /// does depends on the executor's key configuration.
    pub fn executor_key(
        &mut self,
        show: &Show,
        exec: ExecutorId,
        key: usize,
        pressed: bool,
        now: f64,
    ) -> Result<(), StateError> {
        let e = show
            .executor(exec)
            .ok_or(StateError::Unknown("executor", exec))?;
        let func = e.keys.get(key).copied().unwrap_or(KeyFunction::Empty);
        // A hold + turn layer: the key is a modifier too. Hold functions
        // (Flash, Temp, Swap) act as usual; the others wait for the
        // release and are dropped when the encoder was turned meanwhile.
        if e.turns.hold.is_some() {
            let holds = matches!(
                func,
                KeyFunction::Flash | KeyFunction::Temp | KeyFunction::Swap
            );
            if pressed {
                self.held_turn.insert(exec, false);
                if !holds {
                    return Ok(());
                }
            } else {
                let turned = self.held_turn.remove(&exec).unwrap_or(false);
                if !holds {
                    if turned {
                        return Ok(());
                    }
                    self.key_function(show, exec, func, true, now)?;
                    return self.key_function(show, exec, func, false, now);
                }
            }
        }
        self.key_function(show, exec, func, pressed, now)
    }

    /// Turns an executor's encoder (or screen knob) by `steps` detents.
    /// Returns false when the turn should move the executor's value (the
    /// caller does that, as before); true when it fired key functions.
    pub fn executor_turn(
        &mut self,
        show: &Show,
        exec: ExecutorId,
        steps: i32,
        now: f64,
    ) -> Result<bool, StateError> {
        let e = show
            .executor(exec)
            .ok_or(StateError::Unknown("executor", exec))?;
        let held = self.held_turn.get_mut(&exec);
        let action = match (held, e.turns.hold) {
            (Some(t), Some(h)) => {
                *t = true;
                h
            }
            _ => e.turns.turn,
        };
        let TurnAction::Keys { left, right } = action else {
            return Ok(false);
        };
        let func = if steps > 0 { right } else { left };
        for _ in 0..steps.unsigned_abs().min(8) {
            self.key_function(show, exec, func, true, now)?;
            self.key_function(show, exec, func, false, now)?;
        }
        Ok(true)
    }

    /// What a key function does on an executor (press / release).
    pub fn key_function(
        &mut self,
        show: &Show,
        exec: ExecutorId,
        func: KeyFunction,
        pressed: bool,
        now: f64,
    ) -> Result<(), StateError> {
        let e = show
            .executor(exec)
            .ok_or(StateError::Unknown("executor", exec))?;
        let seq = match e.assignment {
            Assignment::Sequence(s) => s,
            _ => {
                self.master_key(show, exec, func, pressed, now)?;
                return Ok(());
            }
        };
        match (func, pressed) {
            (KeyFunction::Speed1, true) => self.executor_reset_speed(show, exec, false, now),
            (KeyFunction::Rate1, true) => self.executor_reset_speed(show, exec, true, now),
            _ => self.sequence_function(show, seq, func, pressed, now),
        }
    }

    /// What a key function does on a sequence, with or without an executor
    /// (executor keys, and the Pool action of a Sequences pool).
    pub fn sequence_function(
        &mut self,
        show: &Show,
        seq: SequenceId,
        func: KeyFunction,
        pressed: bool,
        now: f64,
    ) -> Result<(), StateError> {
        let s = show
            .sequence(seq)
            .ok_or(StateError::Unknown("sequence", seq))?;
        let running = self
            .playbacks
            .get(&seq)
            .is_some_and(|p| p.release.is_none());
        match (func, pressed) {
            (KeyFunction::Flash, _) => self.flash(show, seq, pressed, now)?,
            (KeyFunction::Swap, _) => {
                self.flash(show, seq, pressed, now)?;
                if pressed {
                    self.swap.insert(seq);
                } else {
                    self.swap.remove(&seq);
                }
            }
            (KeyFunction::Temp, true) => {
                if !running {
                    if s.cues.is_empty() {
                        return Err(StateError::EmptySequence(seq));
                    }
                    let first = self.start_index(s);
                    self.start_cue(show, seq, None, first, now);
                    self.playbacks.get_mut(&seq).unwrap().temporary = true;
                }
            }
            (KeyFunction::Temp, false) => {
                if self.playbacks.get(&seq).is_some_and(|p| p.temporary) {
                    self.off(show, seq, now);
                }
            }
            (_, false) => {} // the rest act on press only
            (KeyFunction::Go | KeyFunction::Learn, true) => self.go(show, seq, now)?,
            (KeyFunction::Solo, true) => {
                let others: Vec<SequenceId> = self
                    .playbacks
                    .iter()
                    .filter(|(id, p)| **id != seq && p.release.is_none())
                    .map(|(id, _)| *id)
                    .collect();
                for o in others {
                    self.off(show, o, now);
                }
                self.go(show, seq, now)?;
            }
            (KeyFunction::GoBack, true) => self.back(show, seq, now)?,
            (KeyFunction::Toggle, true) => {
                if running {
                    self.off(show, seq, now)
                } else {
                    self.go(show, seq, now)?
                }
            }
            (KeyFunction::Top, true) => {
                if !s.cues.is_empty() {
                    self.goto(show, seq, 0, now)?
                }
            }
            (KeyFunction::Pause, true) => self.pause(seq, now),
            (KeyFunction::Off, true) => self.off(show, seq, now),
            (KeyFunction::SelectFixtures, true) => {
                let mut ids: Vec<FixtureId> = Vec::new();
                for c in &s.cues {
                    for l in &c.lines {
                        for id in show.line_targets(l) {
                            if !ids.contains(&id) {
                                ids.push(id);
                            }
                        }
                    }
                }
                self.select(ids);
            }
            // Select is the screen's (selected executor); the input runtime
            // and the screen's own key handle it. Speed1 and Rate1 need an
            // executor (key_function).
            (
                KeyFunction::Empty
                | KeyFunction::Select
                | KeyFunction::Load
                | KeyFunction::Goto
                | KeyFunction::HalfSpeed
                | KeyFunction::DoubleSpeed
                | KeyFunction::Link
                | KeyFunction::SpeedX1
                | KeyFunction::Black
                | KeyFunction::Speed1
                | KeyFunction::Rate1,
                true,
            ) => {}
        }
        Ok(())
    }
}

/// Puts newly selected fixtures into the selection grid at the cursor, in
/// selection order: an area is filled row by row; without one a group
/// stored with a grid keeps its shape and anything else runs along the row.
/// Taken cells are skipped. Then moves the cursor once for the whole
/// selection command (MA3 Move Grid Cursor).
fn place_at_cursor(
    show: Option<&Show>,
    sources: &[SelectionSource],
    new: &[FixtureId],
    cells: &mut Vec<GridCell>,
    cursor: &mut GridPos,
    cursor_to: &mut Option<GridPos>,
    mode: GridCursor,
) {
    let from = *cursor;
    if let Some(to) = *cursor_to {
        let row = |y, z| (from.x..=to.x).map(move |x| GridPos::new(x, y, z));
        let area = (from.z..=to.z).flat_map(|z| (from.y..=to.y).flat_map(move |y| row(y, z)));
        // More fixtures than cells: on in the rows below the area.
        let below = (to.y + 1..).flat_map(|y| row(y, from.z));
        let taken: std::collections::HashSet<GridPos> = cells.iter().map(|c| c.pos()).collect();
        let free = area.chain(below).filter(|p| !taken.contains(p));
        let start = cells.len();
        cells.extend(new.iter().zip(free).map(|(f, p)| GridCell::at(*f, p)));
        let last = cells[start..].iter().map(|c| c.y).max().unwrap_or(to.y);
        match mode {
            GridCursor::AppendX => *cursor = GridPos::new(to.x + 1, from.y, from.z),
            GridCursor::NewLine => *cursor = GridPos::new(0, last.max(to.y) + 1, from.z),
            GridCursor::None => return,
        }
        *cursor_to = None;
        return;
    }
    let taken = |cells: &[GridCell], p: GridPos| cells.iter().any(|c| c.pos() == p);
    let mut left: Vec<FixtureId> = new.to_vec();
    // Where the next one goes, and the lowest row used.
    let mut at = from;
    let mut max_y = from.y;
    let row = |cells: &mut Vec<GridCell>, f: FixtureId, at: &mut GridPos| {
        while taken(cells, *at) {
            at.x += 1;
        }
        cells.push(GridCell::at(f, *at));
        at.x += 1;
    };
    for s in sources {
        let group = match (s, show) {
            (SelectionSource::Group(g), Some(show)) => show.group(*g),
            _ => None,
        };
        let ids: Vec<FixtureId> = match (s, group) {
            (SelectionSource::Fixture(f), _) => vec![*f],
            (_, Some(g)) => g.fixtures.clone(),
            _ => vec![],
        };
        let mine: Vec<FixtureId> = ids.iter().copied().filter(|f| left.contains(f)).collect();
        if mine.is_empty() {
            continue;
        }
        left.retain(|f| !mine.contains(f));
        match group.filter(|g| g.grid.len() == g.fixtures.len()) {
            Some(g) => {
                // The group's shape, its first corner at the cursor (moved
                // right past any taken cell).
                let (lo, _) = GridPos::bounds(g.grid.iter().copied()).unwrap_or_default();
                let shape: Vec<(FixtureId, GridPos)> = g
                    .fixtures
                    .iter()
                    .zip(&g.grid)
                    .filter(|(f, _)| mine.contains(f))
                    .map(|(f, c)| (*f, *c - lo))
                    .collect();
                while shape.iter().any(|(_, c)| taken(cells, at + *c)) {
                    at.x += 1;
                }
                cells.extend(shape.iter().map(|(f, c)| GridCell::at(*f, at + *c)));
                let (_, hi) = GridPos::bounds(shape.iter().map(|s| s.1)).unwrap_or_default();
                max_y = max_y.max(at.y + hi.y);
                at.x += hi.x + 1;
            }
            None => mine.into_iter().for_each(|f| row(cells, f, &mut at)),
        }
    }
    for f in left {
        row(cells, f, &mut at);
    }
    match mode {
        GridCursor::AppendX => *cursor = at,
        GridCursor::NewLine => *cursor = GridPos::new(0, max_y + 1, from.z),
        GridCursor::None => {}
    }
}

/// Selected fixtures from selection sources, in order, without repeats.
fn flatten(show: &Show, sources: &[SelectionSource]) -> Vec<FixtureId> {
    let mut out: Vec<FixtureId> = Vec::new();
    for s in sources {
        let ids = match s {
            SelectionSource::Group(g) => show
                .group(*g)
                .map(|g| g.fixtures.clone())
                .unwrap_or_default(),
            SelectionSource::Fixture(f) => vec![*f],
        };
        for id in ids {
            if !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}

/// Takes fixtures out of a selection. A group that loses some of its
/// fixtures turns into its remaining fixtures (it is no longer the group).
/// Taking out a cell of a selected fixture turns that fixture into its
/// other cells.
/// Every (fixture or cell, attribute) the programmer holds, from hand values
/// and from preset/recipe lines (phasers are matched by remove_from_lines).
fn programmer_keys(
    show: &Show,
    lines: &[CueLine],
    values: &BTreeMap<FixtureId, AttributeValues>,
) -> BTreeSet<(FixtureId, Attribute)> {
    let mut keys = BTreeSet::new();
    for (f, v) in values {
        for a in v.keys() {
            for u in show.with_cells(*f) {
                keys.insert((u, a.clone()));
            }
        }
    }
    for l in lines {
        if l.phaser(show).is_some() || matches!(l.content, LineContent::Release(_)) {
            continue;
        }
        for (f, a, _) in crate::render::line_values(show, l) {
            keys.insert((f, a));
        }
    }
    keys
}

fn remove_fixtures(show: &Show, sources: &mut Vec<SelectionSource>, remove: &[FixtureId]) {
    let cells_gone =
        |f: FixtureId| !f.is_cell() && remove.iter().any(|r| r.is_cell() && r.main() == f);
    let touched = |f: FixtureId| remove.contains(&f) || cells_gone(f);
    // A fixture losing some cells becomes its remaining cells.
    let keep = |f: FixtureId, out: &mut Vec<SelectionSource>| {
        if remove.contains(&f) {
        } else if cells_gone(f) {
            out.extend(
                show.with_cells(f)
                    .into_iter()
                    .skip(1)
                    .filter(|c| !remove.contains(c))
                    .map(SelectionSource::Fixture),
            );
        } else {
            out.push(SelectionSource::Fixture(f));
        }
    };
    let mut out = Vec::new();
    for s in sources.drain(..) {
        match s {
            SelectionSource::Fixture(f) => keep(f, &mut out),
            SelectionSource::Group(g) => {
                let members = show
                    .group(g)
                    .map(|g| g.fixtures.clone())
                    .unwrap_or_default();
                if members.iter().any(|f| touched(*f)) {
                    for m in members {
                        keep(m, &mut out);
                    }
                } else {
                    out.push(s);
                }
            }
        }
    }
    // A group that turned into fixtures can repeat loose fixtures already there.
    let mut seen = Vec::new();
    out.retain(|s| {
        let new = !seen.contains(s);
        seen.push(*s);
        new
    });
    *sources = out;
}

/// Longest fade+delay of any line in a cue.
/// Names a phaser line's phaser in the programmer: `p<id>` for a phaser of
/// its own, `s<preset id>` for a phaser preset; `None` for other lines.
/// Clock of one attribute of a phaser line: the line's, or its own when
/// the attribute has its own speed (MA3 speed per attribute).
pub fn phaser_clock_key(line_key: &str, p: &Phaser, attr: &Attribute) -> String {
    if crate::phaser::own_speed(p, attr) {
        format!("{line_key}/{attr}")
    } else {
        line_key.to_string()
    }
}

/// Clock key of a phaser line: a sequence's line is its own (sequence,
/// target, phaser), so phasers with the same programmer-local id in other
/// sequences or on other targets don't share a clock. Before, Storm's
/// "p1" took over the clock of Kikoki's Rush circle "p1": a speed rebase
/// with the wrong rate made the Rushes jump when Storm went on or off.
pub fn phaser_line_clock(l: &CueLine, seq: Option<SequenceId>) -> Option<String> {
    let key = phaser_key(l)?;
    Some(match seq {
        None => key,
        Some(s) => {
            let t = match &l.target {
                Target::Group(g) => format!("g{g}"),
                Target::Fixtures(f) => {
                    let ids: Vec<String> = f.iter().map(|x| x.to_string()).collect();
                    format!("f{}", ids.join(","))
                }
            };
            format!("q{s}:{t}:{key}")
        }
    })
}

/// Clock keys name the fixtures of their line ([`phaser_line_clock`]):
/// moves them along with a fixture renumbering.
pub fn renumber_clocks<V>(m: &mut BTreeMap<String, V>, r: &Renumber) {
    let moved = |key: &str| -> Option<String> {
        let (seq, rest) = key.split_once(":f")?;
        let (ids, phaser) = rest.split_once(':')?;
        let ids = ids
            .split(',')
            .map(|x| {
                let mut f: FixtureId = x.parse().ok()?;
                r.id(&mut f);
                Some(f.to_string())
            })
            .collect::<Option<Vec<_>>>()?;
        Some(format!("{seq}:f{}:{phaser}", ids.join(",")))
    };
    *m = std::mem::take(m)
        .into_iter()
        .map(|(k, v)| (moved(&k).unwrap_or(k), v))
        .collect();
}

pub fn phaser_key(l: &CueLine) -> Option<String> {
    match &l.content {
        LineContent::Phaser(p) => Some(format!("p{}", p.id)),
        LineContent::Preset(id) => Some(format!("s{id}")),
        _ => None,
    }
}

/// Same target and same phaser (an edited phaser is still the same line).
fn same_phaser_line(a: &CueLine, b: &CueLine) -> bool {
    a.target == b.target && phaser_key(a).is_some() && phaser_key(a) == phaser_key(b)
}

pub fn cue_duration(show: &Show, cue: &Cue) -> f64 {
    // In and out timing (MA3 split fade): the cue ends when both are done.
    [cue.in_timing(), cue.out_timing()]
        .into_iter()
        .flat_map(|t| {
            std::iter::once((t.0 + t.1) as f64)
                .chain(cue.lines.iter().map(move |l| l.duration(show, t) as f64))
        })
        .fold(0.0, f64::max)
}

/// What a fixture outputs on an attribute when nothing drives it.
pub fn channel_default(show: &Show, fid: FixtureId, attr: &Attribute) -> Option<f32> {
    show.unit(fid)
        .filter(|u| u.has(attr))
        .map(|u| u.default(attr))
}
/// Slowest rate a rate master can set; 0 would stop time and divide by 0.
pub const MIN_RATE: f32 = 0.02;

fn clamp01(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

// ---- show edits driven by the programmer ------------------------------

/// Stores the programmer as a cue, MA3-style. Without a number the cue goes
/// after the last one. An existing number needs `Overwrite`, `Merge` or
/// `Remove` (which takes the programmer's content out of the cue). A
/// sequence that does not exist yet is created. With `cue_only` in a
/// tracking sequence, the next cue gets back what it had before, so the
/// change does not track on. Returns the cue number.
#[allow(clippy::too_many_arguments)]
pub fn store_cue(
    show: &mut Show,
    state: &EngineState,
    seq: SequenceId,
    number: Option<f64>,
    name: Option<String>,
    fade: Option<f32>,
    mode: crate::edit::StoreMode,
    cue_only: bool,
    filter: &[PresetKind],
    shield: crate::tracking::Shield,
) -> Result<f64, StateError> {
    store_cue_with(
        show, state, seq, number, name, fade, mode, cue_only, filter, shield, false,
    )
}

/// [`store_cue`] with Skip tracked values (dot2-style store setting, off in
/// MA3): programmer values that equal what already tracks into the cue, from
/// the same source, are not written into it (and the cue's own value for
/// them is taken out, so they track).
#[allow(clippy::too_many_arguments)]
pub fn store_cue_with(
    show: &mut Show,
    state: &EngineState,
    seq: SequenceId,
    number: Option<f64>,
    name: Option<String>,
    fade: Option<f32>,
    mode: crate::edit::StoreMode,
    cue_only: bool,
    filter: &[PresetKind],
    shield: crate::tracking::Shield,
    skip_tracked: bool,
) -> Result<f64, StateError> {
    use crate::edit::StoreMode;
    let number = number.map(crate::model::cue_number);
    // MA3 stores anything empty: with nothing in the programmer a new cue
    // (and its sequence) is made empty. An existing cue is left alone.
    let cue_exists = number.is_some_and(|n| {
        show.sequence(seq)
            .is_some_and(|s| s.cues.iter().any(|c| c.number == n))
    });
    if state.programmer.is_empty() && (cue_exists || mode == StoreMode::Remove) {
        return Err(StateError::EmptyProgrammer);
    }
    if let Some(n) = number {
        if !(n.is_finite() && n > 0.0) {
            return Err(StateError::NoCue(n, "store"));
        }
    }
    let mut lines = filter_lines(show, state.programmer_as_lines(show), filter);
    if mode == StoreMode::Release {
        // Store Release: the programmer's attributes become Release lines.
        let mut per: BTreeMap<FixtureId, Vec<Attribute>> = BTreeMap::new();
        for l in &lines {
            let attrs: Vec<(FixtureId, Attribute)> = match &l.content {
                LineContent::Release(_) => continue,
                LineContent::Phaser(_) => {
                    let attrs: BTreeSet<Attribute> = l
                        .phaser(show)
                        .map(|p| crate::phaser::attributes(p).into_iter().collect())
                        .unwrap_or_default();
                    show.line_targets(l)
                        .into_iter()
                        .flat_map(|f| attrs.iter().map(move |a| (f, a.clone())))
                        .collect()
                }
                _ => crate::render::line_values(show, l)
                    .into_iter()
                    .map(|(f, a, _)| (f, a))
                    .collect(),
            };
            for (f, a) in attrs {
                per.entry(f).or_default().push(a);
            }
        }
        lines = crate::tracking::group_releases(per);
    }
    let (prog_lines, prog_values) = if filter.is_empty() {
        (
            state.programmer.lines.clone(),
            state.programmer.values.clone(),
        )
    } else {
        let values = state
            .programmer
            .values
            .iter()
            .map(|(f, v)| {
                let v: AttributeValues = v
                    .iter()
                    .filter(|(a, _)| filter.contains(&a.family()))
                    .map(|(a, x)| (a.clone(), *x))
                    .collect();
                (*f, v)
            })
            .filter(|(_, v)| !v.is_empty())
            .collect();
        (
            filter_lines(show, state.programmer.lines.clone(), filter),
            values,
        )
    };
    if lines.is_empty() && mode != StoreMode::Remove && (cue_exists || !state.programmer.is_empty())
    {
        return Err(StateError::EmptyProgrammer);
    }
    if show.sequence(seq).is_none() {
        if mode == StoreMode::Remove {
            return Err(StateError::Unknown("sequence", seq));
        }
        show.sequences.push(Sequence {
            appearance: None,
            id: seq,
            name: format!("Sequence {seq}"),
            cues: vec![],
            // MA3: new sequences track.
            tracking: true,
            wrap: true,
            off_fade: 0.0,
            auto_start: true,
            auto_stop: true,
            priority: Priority::Normal,
            mib: false,
            off_when_overridden: false,
            off_trigger: Default::default(),
            exclusive_group: None,
            speed_master: None,
            rate_master: None,
            restart: Default::default(),
        });
    }
    let snapshot = show.clone();
    let new_lines = if skip_tracked && mode != StoreMode::Remove {
        lines.clone()
    } else {
        vec![]
    };
    let s = show
        .sequences
        .iter_mut()
        .find(|s| s.id == seq)
        .expect("just ensured");
    let number =
        number.unwrap_or_else(|| s.cues.last().map(|c| c.number.floor() + 1.0).unwrap_or(1.0));
    match s.cues.iter_mut().find(|c| c.number == number) {
        Some(_) if mode == StoreMode::Create => return Err(StateError::CueExists(number)),
        Some(c) => {
            match mode {
                StoreMode::Overwrite => c.lines = lines,
                StoreMode::Append => c.lines.extend(lines),
                StoreMode::Release => {
                    crate::edit::remove_from_lines(
                        &snapshot,
                        &mut c.lines,
                        &prog_lines,
                        &prog_values,
                    );
                    let keys = programmer_keys(&snapshot, &prog_lines, &prog_values);
                    crate::tracking::strip_keys(&snapshot, &mut c.lines, &keys);
                    crate::edit::merge_lines(&snapshot, &mut c.lines, lines);
                }
                StoreMode::Remove => {
                    crate::edit::remove_from_lines(
                        &snapshot,
                        &mut c.lines,
                        &prog_lines,
                        &prog_values,
                    );
                    // MA3 Store /Remove takes the programmer's attributes out
                    // whatever stored them: a preset or recipe line delivering
                    // them goes too (the rest of it stays as plain values).
                    let keys = programmer_keys(&snapshot, &prog_lines, &prog_values);
                    crate::tracking::strip_keys(&snapshot, &mut c.lines, &keys);
                }
                _ => crate::edit::merge_lines(&snapshot, &mut c.lines, lines),
            }
            if let Some(n) = name {
                c.name = n;
            }
            if let Some(f) = fade {
                c.fade = f.max(0.0);
            }
        }
        None if mode == StoreMode::Remove => return Err(StateError::NoCue(number, "remove from")),
        None => {
            s.cues.push(Cue {
                id: 0,
                number,
                name: name.unwrap_or_default(),
                fade: fade.unwrap_or(0.0).max(0.0),
                delay: 0.0,
                trigger: Trigger::Go,
                lines,
                note: String::new(),
                ..Default::default()
            });
            s.cues.sort_by(|a, b| a.number.total_cmp(&b.number));
        }
    }
    if !new_lines.is_empty() {
        crate::tracking::skip_tracked(show, seq, number, &new_lines);
    }
    crate::tracking::after_change(
        &snapshot,
        show,
        seq,
        number,
        crate::tracking::Protect {
            cue_only,
            shield,
            until: None,
        },
    );
    Ok(number)
}

/// Store filter (MA3 filter on Store): keeps only attributes whose family is
/// in `filter` (empty = everything). Presets and phasers that are entirely
/// inside the filter stay linked; a preset that is only partly inside keeps
/// its link for the attributes inside; a mixed phaser is kept whole (it cannot be split).
pub fn filter_lines(show: &Show, lines: Vec<CueLine>, filter: &[PresetKind]) -> Vec<CueLine> {
    if filter.is_empty() {
        return lines;
    }
    let ok = |a: &Attribute| filter.contains(&a.family());
    let mut out = Vec::new();
    for mut line in lines {
        match &line.content {
            LineContent::Values(v) => {
                let v: AttributeValues = v
                    .iter()
                    .filter(|(a, _)| ok(a))
                    .map(|(a, x)| (a.clone(), *x))
                    .collect();
                if v.is_empty() {
                    continue;
                }
                line.content = LineContent::Values(v);
                out.push(line);
            }
            LineContent::Preset(pid) => {
                let Some(p) = show.preset(*pid) else { continue };
                let attrs = p.attributes();
                if attrs.iter().all(ok) {
                    out.push(line);
                } else if attrs.iter().any(ok) {
                    // Only the attributes outside the filter leave the
                    // line; the rest keep the preset link (MA3 links per
                    // fixture and attribute).
                    for (f, a, _) in crate::render::line_values(show, &line) {
                        if !ok(&a) {
                            let e = line.except.entry(f).or_default();
                            if !e.contains(&a) {
                                e.push(a);
                                e.sort();
                            }
                        }
                    }
                    out.push(line);
                }
            }
            LineContent::Phaser(ph) => {
                let keep = ph.steps.iter().any(|s| s.values.keys().any(ok));
                if keep {
                    out.push(line);
                }
            }
            LineContent::Release(attrs) => {
                let attrs: Vec<Attribute> = if attrs.is_empty() {
                    let mut all = BTreeSet::new();
                    for f in show.line_targets(&line) {
                        for u in show.with_cells(f) {
                            if let Some(unit) = show.unit(u) {
                                all.extend(unit.attributes().into_iter().filter(|a| ok(a)));
                            }
                        }
                    }
                    all.into_iter().collect()
                } else {
                    attrs.iter().filter(|a| ok(a)).cloned().collect()
                };
                if attrs.is_empty() {
                    continue;
                }
                line.content = LineContent::Release(attrs);
                out.push(line);
            }
        }
    }
    out
}

/// Stores the current selection as a group (replacing one with that id).
pub fn store_group(
    show: &mut Show,
    state: &EngineState,
    id: GroupId,
    name: Option<String>,
) -> Result<(), StateError> {
    if state.programmer.selection.is_empty() {
        // MA3 stores anything empty: a new group is made empty; an
        // existing one is left alone.
        if show.group(id).is_some() {
            return Err(StateError::NoSelection);
        }
        show.groups.push(Group {
            appearance: None,
            id,
            name: name.unwrap_or_else(|| format!("Group {id}")),
            fixtures: vec![],
            grid: vec![],
        });
        show.groups.sort_by_key(|g| g.id);
        return Ok(());
    }
    let name = name
        .or_else(|| show.group(id).map(|g| g.name.clone()))
        .unwrap_or_else(|| format!("Group {id}"));
    let p = &state.programmer;
    // The selection grid goes with the group (MA3), unless it is one row.
    let grid = if p.grid.is_empty() {
        Vec::new()
    } else {
        p.grid_cells()
            .into_iter()
            .map(|(x, y, z)| GridPos::new(x, y, z))
            .collect()
    };
    let g = Group {
        appearance: None,
        id,
        name,
        fixtures: p.selection.clone(),
        grid,
    };
    match show.groups.iter_mut().find(|g| g.id == id) {
        Some(slot) => *slot = g,
        None => show.groups.push(g),
    }
    Ok(())
}

/// MA3 GridStore: keeps how the first selected fixture's cells are arranged
/// in the selection grid as the arrangement for its type and mode, so Down
/// puts the cells of every such fixture in that shape. One plain row takes
/// the arrangement away. Returns the type's name.
pub fn grid_store(show: &mut Show, state: &EngineState) -> Result<String, StateError> {
    let p = &state.programmer;
    let at: BTreeMap<FixtureId, GridPos> = p
        .selection
        .iter()
        .zip(p.grid_cells())
        .map(|(f, (x, y, z))| (*f, GridPos::new(x, y, z)))
        .collect();
    let (main, cells) = p
        .selection
        .iter()
        .filter(|f| f.is_cell())
        .find_map(|f| {
            let all = show.with_cells(f.main());
            let cells: Option<Vec<GridPos>> = all[1..].iter().map(|c| at.get(c).copied()).collect();
            Some((f.main(), cells?))
        })
        .ok_or(StateError::NoCellGrid)?;
    let (lo, _) = GridPos::bounds(cells.iter().copied()).unwrap_or_default();
    let cells: Vec<GridPos> = cells.into_iter().map(|c| c - lo).collect();
    let f = show.fixture(main).ok_or(StateError::NoCellGrid)?;
    let (type_id, mode) = (f.fixture_type.clone(), f.mode.clone());
    let t = show
        .fixture_types
        .iter_mut()
        .find(|t| t.id == type_id)
        .ok_or(StateError::NoCellGrid)?;
    if let Some(m) = t.modes.iter_mut().find(|m| m.name == mode) {
        m.cell_grid = if GridPos::is_row(cells.iter().copied()) {
            Vec::new()
        } else {
            cells
        };
    }
    Ok(t.name.clone())
}

/// The spread the programmer gives the phaser with this key: each
/// fixture's place from MAtricks and the selection grid, its own phase
/// (Change Phase), and the MAtricks (every line that runs the phaser).
fn programmer_spread(
    show: &Show,
    state: &EngineState,
    key: &Option<String>,
) -> crate::model::PresetSpread {
    let mut s = crate::model::PresetSpread::default();
    let layered = state.programmer.lines_with_layers(show);
    for l in layered
        .iter()
        .filter(|l| l.phaser(show).is_some() && phaser_key(l) == *key)
    {
        let live = l.live(show);
        s.slots.extend(live.spread.iter().map(|(f, x)| (*f, *x)));
        s.phase.extend(live.phase.iter().map(|(f, d)| (*f, *d)));
        if s.matricks.is_none() {
            s.matricks = l.matricks.map(|m| m.matricks).filter(|m| !m.is_off());
        }
    }
    let m = state.programmer.matricks;
    if !m.is_off() && !s.slots.is_empty() {
        s.matricks = Some(m);
    }
    s
}

/// Stores the programmer's hand-set values into a preset. The preset is
/// named by id or by MA3 address ("4.11") and created if it does not exist
/// (an address gives the kind and pool number). `scope` picks the layer
/// (MA3 preset modes): selective = per fixture, global = per fixture type,
/// universal = one value for every fixture; for the shared layers the
/// first fixture (by id) gives the value. `mode` on an existing preset:
/// merge (default), overwrite (drop its old values first), remove (see
/// [`remove_from_preset`]), create (refuse). Returns the id.
pub fn store_preset(
    show: &mut Show,
    state: &EngineState,
    preset: &PresetRef,
    name: Option<String>,
    kind: Option<crate::attribute::PresetKind>,
    scope: Option<crate::edit::PresetScope>,
    mode: Option<crate::edit::StoreMode>,
) -> Result<PresetId, StateError> {
    store_preset_with(
        show,
        state,
        preset,
        name,
        kind,
        scope,
        mode,
        PresetKeep::default(),
    )
}

/// The MA3 store settings on what a preset keeps besides its values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresetKeep {
    /// MAtricks: off leaves them out; the values they gave are stored anyway.
    pub matricks: bool,
    /// Embedded: off stores the values of called presets as the preset's
    /// own, without a link to where they came from.
    pub embedded: bool,
}

impl Default for PresetKeep {
    fn default() -> Self {
        Self {
            matricks: true,
            embedded: true,
        }
    }
}

/// [`store_preset`] with the store settings on what the preset keeps.
#[allow(clippy::too_many_arguments)]
pub fn store_preset_with(
    show: &mut Show,
    state: &EngineState,
    preset: &PresetRef,
    name: Option<String>,
    kind: Option<crate::attribute::PresetKind>,
    scope: Option<crate::edit::PresetScope>,
    mode: Option<crate::edit::StoreMode>,
    keep: PresetKeep,
) -> Result<PresetId, StateError> {
    let id = write_preset(show, state, preset, name, kind, scope, mode, keep)?;
    show.sync_followers();
    Ok(id)
}

/// Update and Store /Remove work on single values; a range has points.
fn not_a_range(p: &Preset) -> Result<(), StateError> {
    match p.is_range() {
        true => Err(StateError::Invalid(format!(
            "Preset {} is a range: change its points with Edit Preset {}",
            p.address(),
            p.address()
        ))),
        false => Ok(()),
    }
}

/// A preset called on its own: the programmer holds no values and only
/// lines of this one static preset.
fn only_preset(show: &Show, p: &Programmer) -> Option<PresetId> {
    let LineContent::Preset(id) = p.lines.first()?.content else {
        return None;
    };
    let same = |l: &CueLine| l.content == LineContent::Preset(id);
    let fixed = show.preset(id).is_some_and(|p| p.phaser().is_none());
    (fixed && p.values.is_empty() && p.lines.iter().all(same)).then_some(id)
}

/// What the programmer holds as fixed values: from the presets it runs (and
/// which one), then the typed ones on top.
type Held = BTreeMap<FixtureId, BTreeMap<crate::Attribute, (f32, Option<PresetId>)>>;
fn programmer_held(show: &Show, p: &Programmer) -> Held {
    let mut out = Held::new();
    for l in p.lines.iter().filter(|l| l.phaser(show).is_none()) {
        // A range gives every fixture its own value; there is no one to take.
        let from = match l.content {
            LineContent::Preset(id) if l.range(show).is_none() => Some(id),
            _ => None,
        };
        for (f, a, v) in crate::render::line_values(show, l) {
            out.entry(f).or_default().insert(a, (v, from));
        }
    }
    for (f, vals) in &p.values {
        let o = out.entry(*f).or_default();
        o.extend(vals.iter().map(|(a, v)| (a.clone(), (*v, None))));
    }
    out
}

/// [`store_preset`] without passing the change on to its followers.
#[allow(clippy::too_many_arguments)]
fn write_preset(
    show: &mut Show,
    state: &EngineState,
    preset: &PresetRef,
    name: Option<String>,
    kind: Option<crate::attribute::PresetKind>,
    scope: Option<crate::edit::PresetScope>,
    mode: Option<crate::edit::StoreMode>,
    keep: PresetKeep,
) -> Result<PresetId, StateError> {
    use crate::attribute::PresetKind;
    use crate::edit::{PresetScope, StoreMode};
    if mode == Some(StoreMode::Append) {
        return Err(StateError::Invalid(
            "append is a cue store option, not a preset one".into(),
        ));
    }
    if mode == Some(StoreMode::Release) {
        return Err(StateError::Invalid(
            "release is a cue store option, not a preset one".into(),
        ));
    }
    if mode == Some(StoreMode::Remove) {
        return remove_from_preset(show, state, preset, scope);
    }
    // A phaser in the programmer (its own, or a phaser preset it runs)
    // goes into the preset too, MA3 style. The last one applied wins.
    let prog_line = state
        .programmer
        .lines
        .iter()
        .rev()
        .find(|l| l.phaser(show).is_some());
    let prog_phaser: Option<Phaser> = prog_line.and_then(|l| l.phaser(show)).cloned();
    // MA3: the phaser's spread goes in with it, as the per-fixture result
    // of MAtricks, selection grid and Change Phase (every line that runs
    // this phaser), plus the MAtricks themselves.
    let prog_spread = prog_line.map(|line| programmer_spread(show, state, &phaser_key(line)));
    let existing = show.resolve_preset(preset).map(|p| p.id);
    if let Some(id) = existing {
        crate::edit::unlocked(show, crate::edit::Pool::Preset, id, "store into")
            .map_err(|e| StateError::Invalid(e.to_string()))?;
    }
    // MA3 stores anything empty: with an empty programmer a new preset is
    // made empty; an existing one is left alone. A programmer that holds
    // only other features still stores nothing (see below).
    let held = programmer_held(show, &state.programmer);
    let empty = held.values().all(|v| v.is_empty()) && prog_phaser.is_none();
    // The MAtricks are part of what is stored: set now, else the ones a
    // called phaser preset plays with. A phaser keeps its places in its
    // spread, so it only takes the ones with a Fade or Delay layer.
    let timed = |m: &crate::matricks::Matricks| {
        m.active
            && m.axes()
                .iter()
                .any(|a| a.fade.is_some() || a.delay.is_some())
    };
    let only = only_preset(show, &state.programmer).and_then(|id| show.preset(id));
    let mut now = state.programmer.matricks;
    // Where Next / Prev stands and how an encoder turns are the
    // programmer's own.
    now.align = Default::default();
    for a in [&mut now.x, &mut now.y, &mut now.z] {
        a.step = None;
    }
    let matricks = Some(now)
        .filter(|m| timed(m) || (prog_phaser.is_none() && !m.is_off()))
        .or_else(|| prog_line.and_then(|l| l.preset_matricks(show)))
        // Not embedded, a copy of a called preset still fans like it.
        .or_else(|| only.filter(|_| !keep.embedded)?.matricks)
        .filter(|_| keep.matricks);
    // Only a preset called: the new one follows it instead of being empty.
    let follow = only.filter(|_| keep.embedded).map(|p| (p.id, p.kind));
    let overwrite = mode == Some(StoreMode::Overwrite);
    if empty && existing.is_some() {
        return Err(StateError::EmptyProgrammer);
    }
    // MA3: a feature pool only takes its own feature group's attributes
    // (the All pool takes any). When nothing in the programmer fits, nothing
    // is stored: no empty preset is made and an existing one is left alone,
    // and the Store says so instead of looking like it worked.
    let target_kind = match existing {
        Some(id) => show.preset(id).map(|p| p.kind),
        None => match preset {
            PresetRef::Id(_) => Some(kind.unwrap_or_default()),
            PresetRef::Address(a) => {
                parse_preset_address(a).and_then(|(pool, _)| PresetKind::from_pool(pool))
            }
        },
    };
    if let Some(k) = target_kind.filter(|k| !empty && *k != PresetKind::All) {
        let fits = |a: &crate::Attribute| a.family() == k;
        let any_value = held.values().any(|v| v.keys().any(fits));
        let any_phaser = prog_phaser
            .as_ref()
            .is_some_and(|ph| crate::phaser::attributes(ph).iter().any(fits));
        if !any_value && !any_phaser {
            let mut kinds: Vec<PresetKind> = Vec::new();
            let all = held
                .values()
                .flat_map(|v| v.keys())
                .cloned()
                .chain(prog_phaser.iter().flat_map(crate::phaser::attributes));
            for a in all {
                let f = a.family();
                if !kinds.contains(&f) {
                    kinds.push(f);
                }
            }
            kinds.sort_by_key(|f| f.pool());
            return Err(StateError::NothingFits(k, kinds));
        }
    }
    let idx = match existing {
        Some(_) if mode == Some(StoreMode::Create) => {
            return Err(StateError::PresetExists(preset_label(preset)))
        }
        Some(id) => show
            .presets
            .iter()
            .position(|p| p.id == id)
            .expect("resolved"),
        None => {
            let (id, kind, number) = match preset {
                PresetRef::Id(id) => (*id, kind.unwrap_or_default(), None),
                PresetRef::Address(a) => {
                    let bad = || StateError::UnknownPreset(a.clone());
                    let (pool, n) = parse_preset_address(a).ok_or_else(bad)?;
                    let pool_kind = PresetKind::from_pool(pool).ok_or_else(bad)?;
                    let n = u16::try_from(n).map_err(|_| bad())?;
                    let id = show.presets.iter().map(|p| p.id).max().unwrap_or(0) + 1;
                    (id, pool_kind, Some(n))
                }
            };
            let mut p = Preset::new(id, String::new(), kind);
            p.number = number;
            // MA3: a new preset takes the mode it is stored in.
            p.mode = Some(scope.unwrap_or_default());
            p.name = name
                .clone()
                .unwrap_or_else(|| format!("Preset {}", p.address()));
            show.presets.push(p);
            show.presets.len() - 1
        }
    };
    let p = &mut show.presets[idx];
    let follow = follow
        .filter(|(id, k)| *id != p.id && (p.kind == PresetKind::All || p.kind == *k))
        .filter(|_| existing.is_none() || overwrite);
    if let Some((id, _)) = follow {
        p.follows = Some(id);
        p.matricks = matricks;
    }
    if empty || follow.is_some() {
        return Ok(p.id);
    }
    let types: BTreeMap<FixtureId, FixtureTypeId> = show
        .fixtures
        .iter()
        .map(|f| (f.id, f.fixture_type.clone()))
        .collect();
    let p = &mut show.presets[idx];
    // No typed mode: the preset's own mode (MA3: the preset's setting wins).
    let scope = scope.unwrap_or_else(|| p.effective_mode());
    if let Some(n) = name {
        p.name = n;
    }
    let kind = p.kind;
    let fits = |a: &crate::Attribute| kind == PresetKind::All || a.family() == kind;
    // The level a fixture's value is stored on.
    let level_of = |fid: FixtureId| match scope {
        PresetScope::Selective => Some(Level::Fixture(fid)),
        // A cell (1.3) has its fixture's type.
        PresetScope::Global => types.get(&fid.main()).map(|t| Level::Type(t.clone())),
        PresetScope::Universal => Some(Level::Shared),
    };
    p.follows = None;
    p.range_off();
    if overwrite {
        p.range = None;
        p.embeds.clear();
        p.content = Preset::empty_content();
        p.spread = None;
        p.matricks = None;
    }
    if matricks.is_some() {
        p.matricks = matricks;
    }
    if let Some(mut ph) = prog_phaser {
        // Only the attributes the pool takes (all for the All pool).
        crate::phaser::to_layered(&mut ph);
        for st in &mut ph.steps {
            st.values.retain(|a, _| fits(a));
            st.relative.retain(|a, _| fits(a));
            for l in st.types.values_mut().chain(st.fixtures.values_mut()) {
                l.retain(|a, _| fits(a));
            }
            st.prune();
        }
        if !crate::phaser::is_moving(&ph) {
            // Nothing moves: its values are fixed ones, on the store's
            // level like typed values (first fixture by id wins).
            let mut fixed: BTreeMap<Level, AttributeValues> = BTreeMap::new();
            for (level, a, v) in crate::phaser::fixed_entries(&ph) {
                let level = match (level, scope) {
                    (Level::Fixture(f), _) => match level_of(f) {
                        Some(l) => l,
                        None => continue,
                    },
                    (Level::Type(_), PresetScope::Universal) => Level::Shared,
                    (l, _) => l,
                };
                fixed.entry(level).or_default().entry(a).or_insert(v);
            }
            for (level, vals) in fixed {
                for (a, v) in vals {
                    p.put_fixed(&level, &a, v);
                }
            }
        } else {
            ph.id = 0;
            ph.from_preset = None;
            if ph.name.is_empty() {
                ph.name = p.name.clone();
            }
            p.set_phaser(ph);
            // Selective and Global keep each fixture's place (MA3 Global
            // adds selective data where fixtures of a type differ);
            // Universal has no per-fixture data, only the MAtricks.
            p.spread = prog_spread
                .map(|mut s| {
                    if scope == PresetScope::Universal {
                        s.slots.clear();
                        s.phase.clear();
                    }
                    s
                })
                .filter(|s| !s.is_empty());
        }
    }
    // Values per level; for the shared levels the first fixture (by id)
    // gives the value. They go into step 1 as fixed values, except where
    // the steps move the attribute (a value is fixed or moving, never
    // both).
    type Write = (f32, Option<PresetId>, FixtureId);
    let mut writes: BTreeMap<Level, BTreeMap<crate::Attribute, Write>> = BTreeMap::new();
    for (fid, vals) in &held {
        let Some(level) = level_of(*fid) else {
            continue;
        };
        let w = writes.entry(level).or_default();
        for (a, v) in vals.iter().filter(|(a, _)| fits(a)) {
            w.entry(a.clone()).or_insert((v.0, v.1, *fid));
        }
    }
    for (level, vals) in writes {
        for (a, (v, from, fid)) in vals {
            if p.put_fixed(&level, &a, v) {
                match from.filter(|id| keep.embedded && *id != p.id) {
                    Some(id) => p.embed(&level, &a, id, fid),
                    None => p.unembed(&level, &a),
                }
            }
        }
    }
    Ok(p.id)
}

/// MA3 Store /Remove on a preset: every attribute that is active in the
/// programmer for a fixture (typed values, and values from presets or
/// lines the programmer runs) is taken out of the preset for that fixture.
/// The preset stays in the pool, empty if nothing is left. Selective data
/// for the fixture always goes; the preset's mode (or the typed one) also
/// takes the fixture type's value (Global) or the shared one (Universal).
/// A programmer phaser takes the preset's phaser out. Refuses when nothing
/// in the preset matched, so the Store does not look like it worked.
fn remove_from_preset(
    show: &mut Show,
    state: &EngineState,
    preset: &PresetRef,
    scope: Option<crate::edit::PresetScope>,
) -> Result<PresetId, StateError> {
    use crate::attribute::PresetKind;
    use crate::edit::PresetScope;
    let id = show
        .resolve_preset(preset)
        .map(|p| p.id)
        .ok_or_else(|| StateError::UnknownPreset(preset_label(preset)))?;
    crate::edit::unlocked(show, crate::edit::Pool::Preset, id, "change")
        .map_err(|e| StateError::Invalid(e.to_string()))?;
    let prog = &state.programmer;
    let mut active: BTreeSet<(FixtureId, crate::Attribute)> = BTreeSet::new();
    let mut phaser = false;
    for l in &prog.lines {
        if l.phaser(show).is_some() {
            phaser = true;
        }
        for (f, a, _) in crate::render::line_values(show, l) {
            active.insert((f, a));
        }
    }
    for (f, vals) in &prog.values {
        for a in vals.keys() {
            active.insert((*f, a.clone()));
        }
    }
    if prog.lines.is_empty() && prog.values.is_empty() {
        return Err(StateError::EmptyProgrammer);
    }
    let types: BTreeMap<FixtureId, FixtureTypeId> = show
        .fixtures
        .iter()
        .map(|f| (f.id, f.fixture_type.clone()))
        .collect();
    let p = show
        .presets
        .iter_mut()
        .find(|p| p.id == id)
        .expect("resolved");
    not_a_range(p)?;
    let scope = scope.unwrap_or_else(|| p.effective_mode());
    let kind = p.kind;
    let fits = |a: &crate::Attribute| kind == PresetKind::All || a.family() == kind;
    let mut removed = 0usize;
    for (f, a) in active.iter().filter(|(_, a)| fits(a)) {
        removed += p.remove_fixed(&Level::Fixture(*f), a) as usize;
        match scope {
            PresetScope::Selective => {}
            PresetScope::Global => {
                if let Some(t) = types.get(&f.main()) {
                    removed += p.remove_fixed(&Level::Type(t.clone()), a) as usize;
                }
            }
            PresetScope::Universal => removed += p.remove_fixed(&Level::Shared, a) as usize,
        }
    }
    if phaser && p.phaser().is_some() {
        p.drop_phaser();
        removed += 1;
    }
    if removed == 0 {
        return Err(StateError::NothingToRemove(p.address()));
    }
    p.follows = None;
    Ok(id)
}

/// MA3 Sequence Update Mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateMode {
    /// Original Content Only: values are changed where they are stored,
    /// which for a tracked value is the earlier cue it tracks from. Nothing
    /// new is added.
    #[default]
    Original,
    /// Add New Content: the whole programmer goes into the active cue.
    AddNew,
}

/// MA3 Update: writes the active programmer into the current cue of running
/// sequences (or just `only`; with `cue` too, into that cue, running or not).
/// `Original` only changes what is already there: hand-set values where
/// they are stored (a tracked value in the cue it comes from), presets
/// replacing one of the same kind on the same target, phasers replacing a
/// phaser on the same target. `AddNew` merges everything into the cue.
/// With `cue_only` the change stops at the updated cue (the next cue keeps
/// what it showed). Returns how many cues changed.
pub fn update_cues(
    show: &mut Show,
    state: &EngineState,
    only: Option<SequenceId>,
    cue: Option<f64>,
    mode: UpdateMode,
    cue_only: bool,
) -> Result<usize, StateError> {
    if state.programmer.is_empty() {
        return Err(StateError::EmptyProgrammer);
    }
    let targets: Vec<(SequenceId, usize)> = match (only, cue) {
        // Update Cue 3 Sequence 1: that cue, running or not.
        (Some(seq), Some(n)) => {
            let s = show
                .sequence(seq)
                .ok_or(StateError::Unknown("sequence", seq))?;
            let idx = s
                .cues
                .iter()
                .position(|c| c.number == n)
                .ok_or(StateError::NoCue(n, "update"))?;
            vec![(seq, idx)]
        }
        _ => state
            .playbacks
            .iter()
            .filter(|(id, pb)| pb.release.is_none() && only.is_none_or(|o| o == **id))
            .map(|(id, pb)| (*id, pb.cue))
            .collect(),
    };
    let kind = |show: &Show, c: &LineContent| match c {
        LineContent::Preset(p) => show.preset(*p).map(|p| p.kind),
        _ => None,
    };
    let mut changed = 0;
    for (seq, idx) in targets {
        let snapshot = show.clone();
        let Some(s) = snapshot.sequence(seq) else {
            continue;
        };
        let Some(cue) = s.cues.get(idx) else {
            continue;
        };
        // New lines per cue index they go into, and (Original) hand-set
        // values to write where they are held.
        let mut writes: BTreeMap<usize, Vec<CueLine>> = BTreeMap::new();
        let mut per: BTreeMap<usize, BTreeMap<FixtureId, AttributeValues>> = BTreeMap::new();
        // The cue already holds some of the values: Update is done, nothing
        // to write for them.
        let mut already = false;
        if mode == UpdateMode::AddNew {
            writes.insert(idx, state.programmer_as_lines(&snapshot));
        } else {
            let held = crate::render::cue_values(&snapshot, s, idx);
            for l in &state.programmer.lines {
                let matches = cue.lines.iter().any(|c| {
                    c.target == l.target
                        && match (&c.content, &l.content) {
                            // A phaser (own or preset) replaces a phaser.
                            _ if c.phaser(&snapshot).is_some() && l.phaser(&snapshot).is_some() => {
                                true
                            }
                            (a @ LineContent::Preset(_), b @ LineContent::Preset(_)) => {
                                kind(&snapshot, a).is_some()
                                    && kind(&snapshot, a) == kind(&snapshot, b)
                            }
                            _ => false,
                        }
                });
                if matches && !cue.lines.contains(l) {
                    writes.entry(idx).or_default().push(l.clone());
                }
            }
            for (fid, vals) in &state.programmer.values {
                for (a, v) in vals {
                    // An equal value changes nothing (MA3 does not add it
                    // again, wherever it is stored).
                    let Some(c) = held.get(&(*fid, a.clone())) else {
                        continue;
                    };
                    if (c.v - v).abs() <= 1e-4 {
                        already = true;
                        continue;
                    }
                    {
                        per.entry(c.src)
                            .or_default()
                            .entry(*fid)
                            .or_default()
                            .insert(a.clone(), *v);
                    }
                }
            }
        }
        writes.retain(|_, v| !v.is_empty());
        per.retain(|_, v| !v.is_empty());
        if writes.is_empty() && per.is_empty() {
            if already {
                changed += 1;
            }
            continue;
        }
        let first = *writes.keys().chain(per.keys()).min().expect("not empty");
        let touched: BTreeSet<usize> = writes.keys().chain(per.keys()).copied().collect();
        let sm = show
            .sequences
            .iter_mut()
            .find(|s| s.id == seq)
            .expect("from snapshot");
        for (ci, new) in writes {
            let lines = &mut sm.cues[ci].lines;
            for n in &new {
                if n.phaser(&snapshot).is_some() {
                    lines.retain(|l| !(l.target == n.target && l.phaser(&snapshot).is_some()));
                }
            }
            crate::edit::merge_lines(&snapshot, lines, new);
        }
        // Hand-set values change inside the lines that hold them (MA3: one
        // value per fixture attribute, never a second line for it).
        for (ci, vals) in &per {
            crate::tidy::write_in_place(&snapshot, &mut sm.cues[*ci].lines, vals);
        }
        for ci in touched {
            crate::tidy::tidy_lines(&snapshot, &mut sm.cues[ci].lines);
        }
        let first_number = s.cues[first].number;
        crate::tracking::after_change(
            &snapshot,
            show,
            seq,
            first_number,
            crate::tracking::Protect {
                cue_only,
                shield: crate::tracking::Shield::Off,
                until: Some(cue.number),
            },
        );
        changed += 1;
    }
    if changed == 0 {
        return Err(StateError::NothingToUpdate);
    }
    Ok(changed)
}

/// MA3 Update on a preset: hand-set values replace what the preset already
/// gives those fixtures; attributes it does not hold are left out.
/// Returns how many values changed.
pub fn update_preset(
    show: &mut Show,
    state: &EngineState,
    preset: &PresetRef,
) -> Result<usize, StateError> {
    let id = show
        .resolve_preset(preset)
        .map(|p| p.id)
        .ok_or_else(|| StateError::UnknownPreset(preset_label(preset)))?;
    crate::edit::unlocked(show, crate::edit::Pool::Preset, id, "update")
        .map_err(|e| StateError::Invalid(e.to_string()))?;
    let snapshot = show.clone();
    let p = show
        .presets
        .iter_mut()
        .find(|p| p.id == id)
        .expect("resolved");
    not_a_range(p)?;
    let mut changed = 0;
    // MA3: Update writes in the preset's mode (selective = per fixture).
    let mode = p.effective_mode();
    for (fid, vals) in &state.programmer.values {
        let Some(u) = snapshot.unit(*fid) else {
            continue;
        };
        let held = p.values_for(&u);
        for (a, v) in vals {
            if held.get(a).is_some_and(|old| old != v) {
                let level = match mode {
                    crate::edit::PresetScope::Selective => Level::Fixture(*fid),
                    crate::edit::PresetScope::Global => Level::Type(u.fixture.fixture_type.clone()),
                    crate::edit::PresetScope::Universal => Level::Shared,
                };
                changed += p.put_fixed(&level, a, *v) as usize;
                p.unembed(&level, a);
            }
        }
    }
    // The preset's phaser cooked into the programmer and changed there (the
    // Phaser editor or the encoders, MA3): Update writes it back.
    let cooked = state
        .programmer
        .lines
        .iter()
        .rev()
        .find_map(|l| match &l.content {
            LineContent::Phaser(ph) if ph.from_preset == Some(id) => Some((l, ph)),
            _ => None,
        });
    if let (Some(old), Some((_, ph))) = (p.phaser().cloned(), cooked) {
        // The cooked phaser holds what moves; the preset's fixed values
        // stay (see Preset::set_phaser).
        let mut moving = old.clone();
        crate::phaser::strip_fixed(&mut moving);
        let mut new = (**ph).clone();
        new.id = old.id;
        new.name = old.name.clone();
        new.from_preset = None;
        crate::phaser::to_layered(&mut new);
        if new != moving {
            p.set_phaser(new);
            changed += 1;
        }
    }
    // A phaser preset running in the programmer with a new spread (MAtricks
    // or Change Phase changed after it was called): the preset takes it for
    // those fixtures (MA3: Update writes the fixtures' phase).
    let key = match cooked {
        Some((l, _)) => phaser_key(l),
        None => Some(format!("s{id}")),
    };
    if p.phaser().is_some() && state.programmer.lines.iter().any(|l| phaser_key(l) == key) {
        let mut new = programmer_spread(&snapshot, state, &key);
        let old = p.spread.clone().unwrap_or_default();
        let mut sp = old.clone();
        if mode == crate::edit::PresetScope::Universal {
            new.slots.clear();
            new.phase.clear();
        } else {
            let fixtures: BTreeSet<FixtureId> = state
                .programmer
                .lines
                .iter()
                .filter(|l| phaser_key(l) == key)
                .flat_map(|l| snapshot.line_targets(l))
                .collect();
            sp.slots.retain(|f, _| !fixtures.contains(f));
            sp.phase.retain(|f, _| !fixtures.contains(f));
            sp.slots.extend(new.slots);
            sp.phase.extend(new.phase);
        }
        sp.matricks = new.matricks.or(sp.matricks);
        if sp != old {
            p.spread = Some(sp).filter(|s| !s.is_empty());
            changed += 1;
        }
    }
    if changed == 0 {
        return Err(StateError::NothingToUpdate);
    }
    p.follows = None;
    show.sync_followers();
    Ok(changed)
}

pub fn preset_label(r: &PresetRef) -> String {
    match r {
        PresetRef::Id(id) => id.to_string(),
        PresetRef::Address(a) => a.clone(),
    }
}
