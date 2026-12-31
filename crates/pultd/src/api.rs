//! WebSocket control API. JSON in both directions; see README for the full
//! list. Requests look like `{"id": 7, "cmd": "go", "sequence": 1}`; the
//! engine answers `{"type": "reply", "id": 7, "ok": true, "data": …}` and
//! pushes `{"type": "state", …}` to every client ~10 times a second, plus
//! `{"type": "show", "show": …}` whenever the show changes.

use crate::engine::Shared;
use crate::rights::{device_list, rights_of, ClientInfo};
use axum::extract::ws::{Message, Utf8Bytes, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::response::{Html, IntoResponse};
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use pult_core::edit::{Edit, PresetScope, StoreMode};
use pult_core::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, watch};

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    /// Does nothing; the UI times the round trip.
    Ping,
    // show
    GetShow,
    PutShow {
        show: Box<Show>,
    },
    /// Saves the next version of the loaded show. With `name`, Save As: from
    /// here on the show has that name, starting at v0001; what is playing and
    /// Oops carry on, and the old show's files stay as they are.
    SaveShow {
        #[serde(default)]
        name: Option<String>,
    },
    ListVersions {
        name: Option<String>,
    },
    LoadShow {
        name: Option<String>,
        version: Option<u32>,
    },
    /// MA3 New Show. `keep` lists the parts of the current show to carry
    /// over (see [`ShowPart`]); left out, nothing is kept.
    NewShow {
        name: String,
        #[serde(default)]
        keep: Vec<ShowPart>,
    },
    /// All saved shows: slug, name, latest version.
    ListShows,
    /// A saved version's file as it is on disk (latest when no version),
    /// for downloading: `{name, version, file}` with the file as text.
    ReadShow {
        name: String,
        version: Option<u32>,
    },
    /// Stores an uploaded show file (version file or autosave, as text) as
    /// the next version of the show it names. Does not load it.
    ImportShow {
        file: String,
    },
    /// Partial show read, first step: another show file's pool objects,
    /// what each uses and how its fixtures match this show (read only;
    /// the read itself is the `read_objects` edit).
    ScanShow {
        file: String,
    },
    /// This machine's IPv4 interfaces, for picking the output interface.
    ListInterfaces,
    /// What happens when a group or preset change leaves cooked cues out
    /// of date: `ask: true` keeps them (listed in `stale_cues` of the
    /// state) so the console can ask; false updates them at once.
    SetRecook {
        ask: bool,
    },
    /// Console/UI setting stored in the show (`null` deletes it).
    SetUi {
        key: String,
        value: Value,
    },
    /// One show edit, e.g. `{"cmd":"edit","op":"put_group","group":{…}}`.
    Edit {
        #[serde(flatten)]
        edit: Edit,
    },
    /// Several edits as one transaction: all or nothing.
    EditBatch {
        edits: Vec<Edit>,
    },
    /// Undo the last show change.
    Oops,
    /// Adds (or replaces) a fixture type from a .gdtf file.
    ImportGdtf {
        file_base64: String,
    },
    // programmer
    /// `mode`: replace (default), add, remove or toggle.
    Select {
        fixtures: Vec<FixtureId>,
        #[serde(default)]
        mode: SelectMode,
    },
    SelectGroup {
        group: GroupId,
        #[serde(default)]
        mode: SelectMode,
    },
    /// MA3 Next / Prev: step through the selection one fixture at a time.
    SelectNext,
    SelectPrev,
    /// Back from stepping to the whole selection.
    SelectAll,
    SetAttribute {
        attribute: Attribute,
        value: f32,
    },
    /// Features window (MA3 sMArt): the channel set (named range) `name` of
    /// an attribute; every selected fixture takes its own type's value.
    SetChannelSet {
        attribute: Attribute,
        name: String,
    },
    /// Color picker: `hsb` = [hue degrees, saturation, brightness] on the
    /// selection; `to` fans to a second colour (Align); `quality` = MA3 Q
    /// (1 = no white emitter); `wheels` = Wheel Mix Mode; `slot` = a wheel
    /// slot picked directly ({attribute, value}).
    SetColor {
        hsb: [f32; 3],
        #[serde(default)]
        to: Option<[f32; 3]>,
        #[serde(default = "one_f32")]
        quality: f32,
        #[serde(default)]
        wheels: pult_core::color::WheelMix,
        #[serde(default)]
        slot: Option<SlotPick>,
    },
    /// `At 0 Thru 100`: fans from `from` to `to` across the selection, by
    /// MAtricks position.
    FanAttribute {
        attribute: Attribute,
        from: f32,
        to: f32,
    },
    /// Selection grid cells (`[]` = one row in selection order).
    SetGrid {
        cells: Vec<pult_core::state::GridCell>,
    },
    /// MA3 grid cursor cell and Move Grid Cursor mode (each optional);
    /// `to` is the far corner of an area (`Grid 0/1 Thru 3/2`).
    SetGridCursor {
        #[serde(default)]
        x: Option<i32>,
        #[serde(default)]
        y: Option<i32>,
        #[serde(default)]
        z: Option<i32>,
        #[serde(default)]
        to: Option<pult_core::model::GridPos>,
        #[serde(default)]
        mode: Option<pult_core::state::GridCursor>,
    },
    /// MA3 GridStore: Down arranges every fixture of this type like this.
    GridStore,
    /// MA3 Down / Up: into the selected fixtures' cells and back.
    SelectDown,
    SelectUp,
    /// One Next/Prev step directly (tap in the selection grid).
    SelectStep {
        step: usize,
    },
    /// MAtricks and Align for the selection (replaces all of them).
    SetMatricks {
        matricks: Matricks,
    },
    /// Relative change from an encoder, e.g. `delta: 0.01`. `linked`: the
    /// attributes the same turn moves (Link Values), so Align stays on.
    NudgeAttribute {
        attribute: Attribute,
        delta: f32,
        #[serde(default)]
        linked: Vec<Attribute>,
    },
    /// `preset`: an id (3) or an MA3 address ("4.11").
    ApplyPreset {
        preset: PresetRef,
    },
    /// Runs a phaser built in the programmer on the selection (MA3: values
    /// that move; Store puts it into a preset or cue). `phaser.id` 0 = a new
    /// one; the reply is `{"id": n}`, the id it has in the programmer. To
    /// run a stored phaser, apply its preset.
    ApplyPhaser {
        phaser: Box<pult_core::Phaser>,
    },
    /// Changes a phaser already in the programmer (by id) without
    /// restarting it: the phaser editor's live edits. Not an Oops step.
    EditProgrammerPhaser {
        phaser: Box<pult_core::Phaser>,
    },
    /// The phaser editor changes a phaser preset called into the
    /// programmer: the first change cooks it into the programmer's own
    /// phaser (MA3; the preset stays as stored until Update / Store),
    /// later ones edit that phaser. The reply is `{"id": n}`.
    EditPresetPhaser {
        preset: pult_core::model::PresetId,
        phaser: Box<pult_core::Phaser>,
    },
    /// MA3 Release: the selection's attributes (none = all) go back to
    /// their default and, stored, stop tracking.
    Release {
        #[serde(default)]
        attributes: Vec<Attribute>,
    },
    /// MA3 At Default: the selection's default values (its own from Store
    /// Default, else the fixture type's) into the programmer.
    AtDefault {
        #[serde(default)]
        attributes: Vec<Attribute>,
    },
    /// MA3 Store Default: the selection's programmer values become those
    /// fixtures' own defaults; `remove` = Store Default /Remove.
    StoreDefault {
        #[serde(default)]
        remove: bool,
    },
    /// MA3 Stomp: phasers on these fixtures (none = the selection) stop and
    /// their attributes hold the static value under them. `attributes`
    /// empty = all. Reply `{"count": n}` unit attributes stomped.
    Stomp {
        #[serde(default)]
        fixtures: Option<Vec<pult_core::FixtureId>>,
        #[serde(default)]
        attributes: Vec<Attribute>,
    },
    /// MA3 Change Phase on programmer phasers for the selection:
    /// `{"op":"even"}` (360), `{"op":{"spread":{"from":0,"to":180}}}`,
    /// `"reset"`, `"invert"`, `{"nudge":15}`. `phaser` = one programmer
    /// phaser id, else all. Reply `{"count": n}`.
    PhaserPhase {
        op: pult_core::state::PhaseOp,
        #[serde(default)]
        phaser: Option<PhaserId>,
    },
    /// MA3 programmer step bar: `{"move":"next"}`, `"prev"`, `"all"`
    /// (toggles All steps), `"first"`, `{"goto":3}` (Step 3, from 1).
    PhaserStep {
        #[serde(rename = "move")]
        to: pult_core::steps::StepMove,
    },
    /// The step swipey on the current step of the selection's programmer
    /// phasers: `delete`, `insert_before`, `insert_after`, `copy_next`,
    /// `move_left`, `move_right`, `keep_first`.
    StepEdit {
        op: pult_core::steps::StepEdit,
    },
    /// A phaser layer encoder for one attribute: `speed` (BPM), `phase`
    /// (degrees, per fixture), `accel` / `decel` / `transition` /
    /// `relative` (1 = 100 %), `width` (beats).
    NudgeLayer {
        layer: pult_core::steps::PhaserLayer,
        attribute: Attribute,
        delta: f32,
        #[serde(default)]
        linked: Vec<Attribute>,
    },
    /// Calculator on a phaser layer: set the value (nudge_layer's units).
    SetLayer {
        layer: pult_core::steps::PhaserLayer,
        attribute: Attribute,
        value: f32,
    },
    /// MA3 Sync for programmer phasers.
    ProgrammerSync {
        on: bool,
    },
    /// MA3 Single Step: programmer phasers stand on the step bar's step.
    ProgrammerSingleStep {
        on: bool,
    },
    /// Encoder bar feature group and dynamic preset pool, shared by every
    /// screen. A field left out stays as it is.
    ProgrammerFeature {
        #[serde(default)]
        feature: Option<String>,
        #[serde(default)]
        pool: Option<String>,
    },
    /// MA3 feature group tapped again: the selection's plain values of
    /// these attributes leave the programmer.
    RemoveValues {
        attributes: Vec<Attribute>,
    },
    /// Hold Step + tap a preset: each preset goes into its own step.
    ApplyPresetStepped {
        preset: PresetRef,
    },
    /// Selects the rest of the selected groups (or of all fixtures).
    Invert,
    /// `Fade 3` / `Delay 0 Thru 2` for the selection; no `from` = remove.
    ProgrammerTiming {
        #[serde(default)]
        delay: bool,
        from: Option<f32>,
        to: Option<f32>,
    },
    /// Per cue: own, tracked and released values.
    TrackSheet {
        sequence: SequenceId,
    },
    /// Fade / Delay encoder layers: moves the individual fade (`delay:
    /// false`) or delay of the active selection by `delta` seconds. `fan`:
    /// each fixture moves by `delta` times its MAtricks fan position, so
    /// the first stays and the last moves most (a ripple).
    NudgeTiming {
        #[serde(default)]
        delay: bool,
        delta: f32,
        #[serde(default)]
        fan: bool,
    },
    /// Removes the individual fade (or delay) of the active selection.
    ClearTiming {
        #[serde(default)]
        delay: bool,
    },
    /// MA3 three-step Clear: selection, then active values, then all.
    Clear,
    ClearSelection,
    ClearActive,
    ClearAll,
    /// Writes the programmer into running cues that already hold those
    /// values (all running sequences, or just `sequence`).
    /// With `sequence` and `cue`: that cue, running or not.
    Update {
        sequence: Option<SequenceId>,
        #[serde(default)]
        cue: Option<f64>,
        /// original (default: change values where they are stored, a
        /// tracked value in its source cue) or add_new (all into the cue).
        #[serde(default)]
        mode: pult_core::state::UpdateMode,
        /// The change stops at the updated cue (MA3 Cue Only).
        #[serde(default)]
        cue_only: bool,
    },
    UpdatePreset {
        preset: PresetRef,
    },
    StoreCue {
        sequence: SequenceId,
        number: Option<f64>,
        name: Option<String>,
        fade: Option<f32>,
        #[serde(default)]
        mode: StoreMode,
        /// Tracking sequences: keep the next cue as it was (MA3 Cue Only).
        #[serde(default)]
        cue_only: bool,
        /// Store filter: only these attribute families (empty = all).
        #[serde(default)]
        filter: Vec<PresetKind>,
        /// MA3 Tracking Shield: off, up_from_zero (↑0), above_zero (>0).
        #[serde(default)]
        shield: pult_core::tracking::Shield,
        /// Skip tracked values (dot2-style, off like MA3): values equal to
        /// what tracks into the cue from the same source are not stored.
        #[serde(default)]
        skip_tracked: bool,
        /// MA3 Data Source Output (see [`Command::StorePreset`]).
        #[serde(default)]
        output: bool,
    },
    StoreGroup {
        group: GroupId,
        name: Option<String>,
    },
    /// `preset`: an id or an address; a new address takes its kind from
    /// the pool (4.x = Color). `kind` is for new presets named by id.
    StorePreset {
        preset: PresetRef,
        name: Option<String>,
        kind: Option<PresetKind>,
        /// selective, global (per fixture type), universal. None: an existing
        /// preset's own mode, else selective.
        #[serde(default)]
        scope: Option<PresetScope>,
        /// On an existing preset: merge (default), overwrite, remove, create.
        #[serde(default)]
        mode: Option<StoreMode>,
        /// MA3 MAtricks store setting: false leaves the MAtricks out.
        #[serde(default = "yes")]
        matricks: bool,
        /// MA3 Embedded store setting: false stores the values of called
        /// presets without a link to them.
        #[serde(default = "yes")]
        embedded: bool,
        /// MA3 Data Source Output: what the stage shows now instead of the
        /// programmer, for the selection, or every fixture without one.
        /// Remove and Release still go by the programmer.
        #[serde(default)]
        output: bool,
    },
    /// MA3 Edit Cue: the cue's lines replace the programmer.
    LoadCue {
        sequence: SequenceId,
        number: f64,
    },
    /// Programmer modes.
    Blind {
        on: bool,
    },
    Highlight {
        on: bool,
    },
    Freeze {
        on: bool,
    },
    /// Shows a cue in the blind frame; no `sequence` turns Preview off.
    Preview {
        sequence: Option<SequenceId>,
        cue: Option<f64>,
    },
    /// Programmer fade time in seconds (0 = snap).
    ProgrammerFade {
        seconds: f32,
    },
    // playback
    Go {
        sequence: SequenceId,
    },
    Back {
        sequence: SequenceId,
    },
    Goto {
        sequence: SequenceId,
        cue: usize,
    },
    /// MA3 Load: cue `number` is where the sequence goes next (see
    /// EngineState::loaded). Not to be confused with LoadCue (Edit Cue).
    Load {
        sequence: SequenceId,
        number: f64,
    },
    Off {
        sequence: SequenceId,
    },
    Pause {
        sequence: SequenceId,
    },
    Flash {
        sequence: SequenceId,
        on: bool,
    },
    /// Executor commands take `executor` (id) or `slot` (+ optional `page`,
    /// default: the current page), so a controller can address "fader 3 on
    /// whatever page is up".
    ExecutorGo {
        #[serde(flatten)]
        at: ExecRef,
    },
    ExecutorBack {
        #[serde(flatten)]
        at: ExecRef,
    },
    ExecutorOff {
        #[serde(flatten)]
        at: ExecRef,
    },
    ExecutorPause {
        #[serde(flatten)]
        at: ExecRef,
    },
    ExecutorFlash {
        #[serde(flatten)]
        at: ExecRef,
        on: bool,
    },
    /// Press (`pressed: true`) or release of executor key `key` (0-based);
    /// what it does comes from the executor's key configuration.
    ExecutorKey {
        #[serde(flatten)]
        at: ExecRef,
        key: usize,
        pressed: bool,
    },
    /// Press or release of one key function on an executor, without a
    /// key (what tapping its display does: Executor settings > Display).
    ExecutorFn {
        #[serde(flatten)]
        at: ExecRef,
        func: pult_core::KeyFunction,
        pressed: bool,
    },
    /// The same on a sequence, on an executor or not (Pool action of a
    /// Sequences pool: Go+, Toggle, Flash, Temp ...).
    SequenceFn {
        sequence: SequenceId,
        func: pult_core::KeyFunction,
        pressed: bool,
    },
    Fader {
        #[serde(flatten)]
        at: ExecRef,
        value: f32,
    },
    /// The finger left a touch fader: it goes where the executor's On
    /// release setting says (Pult addition).
    FaderRelease {
        #[serde(flatten)]
        at: ExecRef,
        /// The second of two quick taps that did not move the fader.
        #[serde(default)]
        double_tap: bool,
    },
    /// A strip knob: the Speed or Rate of the executor's sequence (0..1,
    /// 0.5 = normal).
    ExecKnob {
        #[serde(flatten)]
        at: ExecRef,
        func: pult_core::KnobFunction,
        value: f32,
    },
    /// Turn an executor's knob by `steps` detents: its turn functions
    /// (Turns) when it has them; `{"turned": false}` = move the value instead.
    ExecTurn {
        #[serde(flatten)]
        at: ExecRef,
        steps: i32,
    },
    /// Tap tempo on a speed master (same as its Learn key): `master`
    /// (1-16) or an executor it is assigned to.
    Learn {
        #[serde(default)]
        master: Option<pult_core::model::SpeedMasterId>,
        #[serde(flatten)]
        at: ExecRef,
    },
    /// Sets a speed master's BPM (`null` clears it: phasers use their
    /// own): `master` (1-16) or an executor it is assigned to.
    SpeedBpm {
        #[serde(default)]
        master: Option<pult_core::model::SpeedMasterId>,
        #[serde(flatten)]
        at: ExecRef,
        bpm: Option<f32>,
    },
    /// Where a speed master's BPM comes from: `manual` (Learn, typed
    /// BPM) or `link` (Ableton Link tempo). `master` (1-16) or an
    /// executor it is assigned to.
    BpmSource {
        #[serde(default)]
        master: Option<pult_core::model::SpeedMasterId>,
        #[serde(flatten)]
        at: ExecRef,
        source: pult_core::model::BpmSource,
    },
    /// MA3 Speed1: a speed master (`master` 1-16) back to 60 BPM with
    /// its fader in the middle; or an executor (speed master, or a
    /// sequence: its speed master and own speed).
    Speed1 {
        #[serde(default)]
        master: Option<pult_core::model::SpeedMasterId>,
        #[serde(flatten)]
        at: ExecRef,
    },
    /// MA3 Rate1: rate back to 1:1. `master` (1-16, a speed master used
    /// as rate master), an executor (rate master, speed master, or a
    /// sequence: its own rate), or neither = the rate master executors.
    Rate1 {
        #[serde(default)]
        master: Option<pult_core::model::SpeedMasterId>,
        #[serde(flatten)]
        at: ExecRef,
    },
    /// Sets a speed master's level without an executor (MA3 `Master 3.n
    /// At 50`): 0..1, 0.5 = normal speed.
    SpeedLevel {
        master: pult_core::model::SpeedMasterId,
        value: f32,
    },
    Page {
        page: u16,
    },
    GrandMaster {
        value: f32,
    },
    Blackout {
        on: bool,
    },
    /// All DMX output (Art-Net and sACN) on or off. Off sends no packets at
    /// all (sACN streams are terminated), so another console can have the
    /// lights. Kept in `station.json`, not in the show; snapshot `output`.
    Output {
        on: bool,
    },
    GetState,
    // controller input
    /// A value from a controller the browser reads (gamepad).
    Input {
        #[serde(flatten)]
        event: pult_core::input::InputEvent,
    },
    /// Learn: report the next control that moves (state `input.learned`).
    InputLearn {
        on: bool,
    },
    /// Menu > Controllers open (lights) or closed (None): controller input
    /// stops acting, the controls show these lights. Refresh within 5 s.
    InputEdit {
        lights: Option<Vec<pult_core::input::EditLight>>,
    },
    /// A pop-up opened from this executor is open on the screen (None =
    /// closed): its controls turn the list cursor and pick until it
    /// closes. Refresh within 5 s.
    /// Configure display open on one screen opens it on every screen (each
    /// with its own settings); closing it closes it everywhere. Runtime
    /// only, not saved: snapshot `display_config`.
    DisplayConfig {
        open: bool,
    },
    /// Lock (MA3 desk lock, Pult split): `screens` = every screen shows the
    /// lock and takes no touches or keys (unlock: four corners or F9 on a
    /// screen); `controls` = controllers do nothing. Both false = unlocked.
    /// Runtime only, not saved: snapshot `lock`.
    /// With a lock password set, taking any lock off needs `password`
    /// (five wrong tries: 30 s wait).
    Lock {
        #[serde(default)]
        screens: bool,
        #[serde(default)]
        controls: bool,
        #[serde(default)]
        password: Option<String>,
    },
    /// Set (Some) or remove (None / empty) the lock password. Only while
    /// nothing is locked. Kept in station.json, not in the show.
    LockPassword {
        #[serde(default)]
        password: Option<String>,
    },
    InputGrab {
        #[serde(default)]
        executor: Option<pult_core::model::ExecutorId>,
    },
    /// Replace the whole controller setup.
    SetInput {
        input: pult_core::input::InputConfig,
    },
    /// Add a binding, replacing one on the same hardware control.
    InputBind {
        binding: pult_core::input::Binding,
    },
    InputUnbind {
        device: String,
        control: pult_core::input::Control,
        /// Only the ring pad binding (true) or only the other one (false).
        #[serde(default)]
        ring: Option<bool>,
    },
    /// A controller layout (Menu > Controllers) applied: its bindings
    /// replace the ones it made before; hand-made bindings stay.
    InputSurface {
        surface: String,
        bindings: Vec<pult_core::input::Binding>,
    },
    /// Replace every binding of one device with its profile's default layout.
    InputResetDevice {
        device: String,
    },
    /// Sets one device's ring (its position, size, colour); adds it if
    /// the device has none.
    InputRing {
        ring: pult_core::input::Ring,
    },
    /// The surface rings move on: executors per row and its first
    /// executor (left out = unchanged).
    ButtonGrid {
        width: u16,
        #[serde(default)]
        first: Option<u16>,
        /// Turn the controller rings off (true) or on (false).
        #[serde(default)]
        off: Option<bool>,
    },
    /// Command key lights, by key label, from the screen that gets the
    /// command keys (`input_keys`); keys bound to a controller show them.
    /// Each part is left out by a screen that doesn't own it: the encoders
    /// come from the screen that takes the encoders (`input_owner`).
    KeyLights {
        #[serde(default)]
        lights: Option<std::collections::BTreeMap<String, pult_core::input::Light>>,
        /// A command is typed: executor keys and ring pads name their
        /// executor for it instead of pressing it.
        #[serde(default)]
        typing: Option<bool>,
        /// Encoder bar encoders (1-6) whose attribute has a programmer
        /// value: their knobs' rings blink in Encoders mode.
        #[serde(default)]
        encoders: Option<Vec<u8>>,
    },
}

#[derive(Debug, Deserialize, Default)]
pub struct ExecRef {
    pub executor: Option<ExecutorId>,
    pub slot: Option<u16>,
    pub page: Option<u16>,
}

#[derive(Clone)]
pub struct AppState {
    pub engine: Shared,
    /// Connected screens (see `rights`).
    pub clients: crate::rights::Clients,
    /// Messages every screen must get (show changes, controller events, ...).
    pub events: broadcast::Sender<String>,
    /// The latest state snapshot; screens that are behind skip older ones.
    pub snapshot: watch::Sender<Utf8Bytes>,
    /// A command may have changed something: `broadcaster` sends a snapshot now.
    pub changed: std::sync::Arc<tokio::sync::Notify>,
    /// Every output frame, for open 3D windows (`/frames`).
    pub frames: crate::output::Frames,
    pub library: std::sync::Arc<pult_library::Library>,
    /// linkscope relay for DJ decks windows (`decks.rs`).
    pub decks: std::sync::Arc<crate::decks::Decks>,
    /// Folder of the built web UI, when pultd serves one (`ui_build`).
    pub ui: Option<std::path::PathBuf>,
}

/// Identifies the UI build pultd serves right now: a hash of its
/// index.html, which names the hashed script and style files. Screens get
/// it in `hello` and as `{type: "ui"}` when it changes, and reload.
pub fn ui_build(dir: Option<&std::path::Path>) -> Option<String> {
    use std::hash::{Hash, Hasher};
    let html = std::fs::read(dir?.join("index.html")).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    html.hash(&mut h);
    Some(format!("{:016x}", h.finish()))
}

/// How long one message to a screen may take before the screen counts as
/// gone (a dead Wi-Fi link or a sleeping laptop never answers).
const SEND_TIMEOUT: Duration = Duration::from_secs(5);
/// pultd pings every screen this often and drops one that has sent nothing
/// (not even the browser's automatic pong) for `SILENT_LIMIT`.
const PING_EVERY: Duration = Duration::from_secs(3);
const SILENT_LIMIT: Duration = Duration::from_secs(10);

/// Snapshots a screen may have on the way before it gets the next one. A
/// screen that reads slowly gets fewer, newer ones, instead of a growing
/// backlog that every reply would have to wait behind.
const IN_FLIGHT: u64 = 2;
/// A screen sends this for every snapshot it has taken in. No reply.
const SEEN: &str = r#"{"cmd":"seen"}"#;

type Tx = futures_util::stream::SplitSink<WebSocket, Message>;

/// Sends one text message; false when the screen is gone or too slow.
async fn put(tx: &mut Tx, text: impl Into<Utf8Bytes>) -> bool {
    send(tx, Message::Text(text.into())).await
}

async fn send(tx: &mut Tx, msg: Message) -> bool {
    matches!(
        tokio::time::timeout(SEND_TIMEOUT, tx.send(msg)).await,
        Ok(Ok(()))
    )
}

/// The whole show as the `show` message.
fn show_message(state: &AppState) -> String {
    let e = crate::engine::lock(&state.engine);
    json!({ "type": "show", "rev": e.show_rev, "show": e.show }).to_string()
}

/// Cache rules for the web UI: index.html and other unhashed files are
/// checked with pultd on every load (a cheap 304 when unchanged), so a new
/// UI build shows up at once; Vite's hashed files under /assets never
/// change and are kept for good.
async fn cache_headers(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::http::{header, HeaderValue};
    let hashed = req.uri().path().starts_with("/assets/");
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    if !h.contains_key(header::CACHE_CONTROL) {
        h.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static(if hashed {
                "public, max-age=31536000, immutable"
            } else {
                "no-cache"
            }),
        );
    }
    res
}

/// `/ws` is the API, `/frames` the output for 3D windows, `/debug` the bare debug page. Everything else is the
/// built web UI when there is one, else the debug page at `/`.
pub fn router(state: AppState, ui_dir: Option<std::path::PathBuf>) -> Router {
    let debug = || async { Html(include_str!("../static/debug.html")) };
    let r = Router::new()
        .route("/ws", get(ws_handler))
        .route("/frames", get(frames_handler))
        .route("/debug", get(debug))
        .route("/status", get(status))
        .route("/decks/asset/{*path}", get(decks_asset))
        .route("/fixture-body", get(fixture_body));
    let r = match ui_dir {
        Some(dir) => r.fallback_service(tower_http::services::ServeDir::new(dir)),
        None => r.route("/", get(debug)),
    };
    r.layer(axum::middleware::from_fn(cache_headers))
        .with_state(state)
}

#[derive(Deserialize)]
struct BodyQuery {
    id: String,
    #[serde(default)]
    mode: String,
}

/// `/fixture-body?id=…&mode=…`: the parts of a fixture type for the 3D window
/// (see `pult_gdtf::model`), 404 when its file has none. Never touches the
/// engine, so reading a big file can't hold up the output.
async fn fixture_body(
    axum::extract::Query(q): axum::extract::Query<BodyQuery>,
    State(state): State<AppState>,
) -> axum::response::Response {
    let library = state.library.clone();
    let body =
        tokio::task::spawn_blocking(move || library.body(&q.id, &q.mode).map(|b| b.to_bytes()));
    match body.await {
        Ok(Some(bytes)) => (
            [(axum::http::header::CONTENT_TYPE, "application/octet-stream")],
            bytes,
        )
            .into_response(),
        _ => axum::http::StatusCode::NOT_FOUND.into_response(),
    }
}

/// `/status`: what the Pult Engine window and Pult's start screen show.
/// `pult` says it is a Pult engine and not something else on the port.
async fn status(State(state): State<AppState>) -> axum::Json<Value> {
    let (show, output) = {
        let e = crate::engine::lock(&state.engine);
        (e.show.name.clone(), e.station.output.enabled)
    };
    let screens = state.clients.lock().unwrap().len();
    axum::Json(json!({
        "pult": env!("CARGO_PKG_VERSION"),
        "show": show,
        "output": output,
        "screens": screens,
    }))
}

/// A waveform/track file of linkscope's, for the DJ decks window.
async fn decks_asset(
    axum::extract::Path(path): axum::extract::Path<String>,
    State(state): State<AppState>,
) -> axum::response::Response {
    let decks = state.decks.clone();
    match tokio::task::spawn_blocking(move || decks.asset(&path)).await {
        Ok(Ok((kind, body))) => (
            [
                (axum::http::header::CONTENT_TYPE, kind),
                (
                    axum::http::header::CACHE_CONTROL,
                    "max-age=3600".to_string(),
                ),
            ],
            body,
        )
            .into_response(),
        Ok(Err(code)) => axum::http::StatusCode::from_u16(code)
            .unwrap_or(axum::http::StatusCode::BAD_GATEWAY)
            .into_response(),
        Err(_) => axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Closest two snapshots sent for commands follow each other: a moving fader
/// sends commands all the time, and every screen gets each snapshot.
const PROMPT_GAP: Duration = Duration::from_millis(30);

/// Pushes state snapshots and show changes to all clients: every 40 ms, and
/// a snapshot right after a command, so a tap shows without waiting for the
/// next beat.
pub async fn broadcaster(state: AppState) {
    let mut tick = tokio::time::interval(Duration::from_millis(40));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut last_rev = 0;
    let mut ui = ui_build(state.ui.as_deref());
    let mut n = 0u32;
    let mut next_prompt = tokio::time::Instant::now();
    loop {
        // A beat that comes while a prompt waits out its gap covers it.
        let beat = tokio::select! {
            biased;
            _ = tick.tick() => true,
            _ = async {
                state.changed.notified().await;
                tokio::time::sleep_until(next_prompt).await;
            } => false,
        };
        n = n.wrapping_add(1);
        // A new UI build (npm run build while pultd runs): every screen
        // reloads. Missing mid-build counts as no change.
        if n % 50 == 0 {
            if let Some(now) = ui_build(state.ui.as_deref()) {
                if ui.as_ref() != Some(&now) {
                    tracing::info!("new UI build {now}; screens reload");
                    let _ = state
                        .events
                        .send(json!({ "type": "ui", "ui": now }).to_string());
                    ui = Some(now);
                }
            }
        }
        if state.events.receiver_count() == 0 {
            continue;
        }
        let (snapshot, show) = {
            let e = crate::engine::lock(&state.engine);
            // The whole show is large: it keeps to the beat, and so does the
            // snapshot that goes with it.
            if !beat && e.show_rev != last_rev {
                continue;
            }
            let show = (e.show_rev != last_rev).then(|| {
                last_rev = e.show_rev;
                json!({ "type": "show", "rev": e.show_rev, "show": e.show }).to_string()
            });
            (e.snapshot(), show)
        };
        if let Some(s) = show {
            let _ = state.events.send(s);
        }
        let mut snapshot = snapshot;
        snapshot["type"] = json!("state");
        state.snapshot.send_replace(snapshot.to_string().into());
        if !beat {
            next_prompt = tokio::time::Instant::now() + PROMPT_GAP;
            tick.reset();
        }
    }
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    ConnectInfo(addr): ConnectInfo<std::net::SocketAddr>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| client(socket, state, addr))
}

/// `/frames`: every output frame (`output::Frames`) for one 3D window. Its own
/// connection, read by the window's worker, so neither a busy page nor the
/// snapshots hold frames up, and frames never hold up replies.
async fn frames_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| send_frames(socket, state.frames.subscribe()))
}

/// A frame like the one before is only sent this often: a still stage costs
/// next to nothing, and the window can tell a dead connection.
const STILL_EVERY: Duration = Duration::from_secs(1);

async fn send_frames(socket: WebSocket, mut frames: broadcast::Receiver<axum::body::Bytes>) {
    let (mut tx, mut rx) = socket.split();
    let mut last = axum::body::Bytes::new();
    let mut sent = tokio::time::Instant::now();
    loop {
        tokio::select! {
            frame = frames.recv() => match frame {
                Ok(frame) => {
                    // Without the time in front.
                    if last.get(8..) == frame.get(8..) && sent.elapsed() < STILL_EVERY {
                        continue;
                    }
                    if !send(&mut tx, Message::Binary(frame.clone())).await {
                        return;
                    }
                    (last, sent) = (frame, tokio::time::Instant::now());
                }
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(_) => return,
            },
            msg = rx.next() => match msg {
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {}
            },
        }
    }
}

static NEXT_CLIENT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Removes the client from the list when its connection ends.
struct ClientGuard(crate::rights::Clients, u64, Shared);
impl Drop for ClientGuard {
    fn drop(&mut self) {
        let left = self.0.lock().unwrap().remove(&self.1);
        // Keys and encoders go back to the screen that claimed them before.
        let mut e = crate::engine::lock(&self.2);
        e.claim_input(self.1, false, false);
        e.set_cmdline(self.1, false);
        if let Some(d) = left.and_then(|c| e.station.devices.get_mut(&c.key?)) {
            d.seen = unix_now();
            e.save_station();
        }
        drop(e);
        // Controllers this screen read in its browser go back to this machine.
        crate::input::set_remote(self.1, &[], &[], None);
    }
}

async fn client(socket: WebSocket, state: AppState, addr: std::net::SocketAddr) {
    let id = NEXT_CLIENT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let ip = addr.ip().to_canonical();
    state.clients.lock().unwrap().insert(
        id,
        ClientInfo {
            id,
            addr: ip.to_string(),
            local: ip.is_loopback(),
            screen: None,
            device: String::new(),
            key: None,
        },
    );
    let _guard = ClientGuard(state.clients.clone(), id, state.engine.clone());
    let (tx, mut rx) = socket.split();
    let (replies, replies_rx) = mpsc::unbounded_channel::<Value>();
    let (decks_on, decks_on_rx) = watch::channel(false);
    let (seen, seen_rx) = watch::channel(0);
    // The screen itself says when it has taken in a snapshot (`seen`). A
    // browser answers pings even while its page is busy, so pings only
    // count for clients that never say so.
    let mut says_seen = false;
    let mut writer = tokio::spawn(write_screen(
        tx,
        state.clone(),
        replies_rx,
        decks_on_rx,
        seen_rx,
    ));
    loop {
        // Every screen answers pings, so silence means it is gone.
        let msg = tokio::select! {
            msg = tokio::time::timeout(SILENT_LIMIT, rx.next()) => msg,
            _ = &mut writer => break,
        };
        let text = match msg {
            Ok(Some(Ok(Message::Text(t)))) => t.to_string(),
            Ok(Some(Ok(Message::Pong(n)))) => {
                if let (false, Ok(n)) = (says_seen, n.as_ref().try_into()) {
                    seen.send_replace(u64::from_be_bytes(n));
                }
                continue;
            }
            Ok(None | Some(Err(_) | Ok(Message::Close(_)))) => break,
            Ok(Some(Ok(_))) => continue,
            Err(_) => {
                tracing::info!("screen {id} ({ip}) stopped answering; dropping it");
                break;
            }
        };
        if text == SEEN {
            let before = if says_seen { *seen.borrow() } else { 0 };
            says_seen = true;
            seen.send_replace(before + 1);
            continue;
        }
        if let Some(on) = decks_watch(&text) {
            decks_on.send_if_modified(|was| std::mem::replace(was, on) != on);
            continue;
        }
        let reply = if let Some(reply) = screen_command(&state, id, &text) {
            Some(reply)
        } else if let Some(reply) = controller_command(id, &text, &replies) {
            reply
        } else if is_slow(&text) {
            // On its own task (library downloads), so a slow download never
            // holds up this screen's other commands.
            let (state, replies) = (state.clone(), replies.clone());
            tokio::spawn(async move {
                let _ = replies.send(handle_async(&state, &text).await);
            });
            None
        } else {
            Some(handle(&state, &text))
        };
        if let Some(reply) = reply {
            let _ = replies.send(reply);
        }
    }
    writer.abort();
}

/// Sends one screen everything it gets, on a task of its own: however slowly
/// the screen reads, its commands run at once and their replies go out next.
/// Ends when the screen is gone or too slow.
async fn write_screen(
    mut tx: Tx,
    state: AppState,
    mut replies: mpsc::UnboundedReceiver<Value>,
    mut decks_on: watch::Receiver<bool>,
    // How many snapshots the screen has taken in.
    mut seen: watch::Receiver<u64>,
) {
    let mut events = state.events.subscribe();
    let mut snapshot = state.snapshot.subscribe();
    // DJ decks feed: only to screens with a DJ decks window open.
    let mut decks = state.decks.tx.subscribe();
    let mut watching = DecksWatch(state.decks.clone(), false);

    let hello = {
        let e = crate::engine::lock(&state.engine);
        json!({ "type": "hello", "engine": "pult", "version": env!("CARGO_PKG_VERSION"), "ui": ui_build(state.ui.as_deref()), "rev": e.show_rev, "show": e.show })
    };
    if !put(&mut tx, hello.to_string()).await {
        return;
    }
    let mut ping = tokio::time::interval(PING_EVERY);
    ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // Every ping carries how many snapshots went out before it.
    let mut sent = 0u64;
    loop {
        let room = sent.saturating_sub(*seen.borrow_and_update()) < IN_FLIGHT;
        let ok = tokio::select! {
            biased;
            reply = replies.recv() => match reply {
                Some(reply) => put(&mut tx, reply.to_string()).await,
                None => false,
            },
            ev = events.recv() => match ev {
                Ok(text) => put(&mut tx, text).await,
                // It missed messages, maybe a show change: send the whole
                // show again.
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    put(&mut tx, show_message(&state)).await
                }
                Err(_) => false,
            },
            _ = ping.tick() => {
                send(&mut tx, Message::Ping(sent.to_be_bytes().to_vec().into())).await
            }
            Ok(()) = decks_on.changed() => {
                watching.1 = *decks_on.borrow_and_update();
                decks = decks.resubscribe();
                match state.decks.watch(watching.1) {
                    Some(last) => put(&mut tx, last).await,
                    None => true,
                }
            }
            Ok(()) = snapshot.changed(), if room => {
                let text = snapshot.borrow_and_update().clone();
                sent += 1;
                put(&mut tx, text).await
                    && send(&mut tx, Message::Ping(sent.to_be_bytes().to_vec().into())).await
            }
            ev = decks.recv(), if watching.1 && room => match ev {
                Ok(text) => put(&mut tx, text).await,
                Err(broadcast::error::RecvError::Lagged(_)) => true,
                Err(_) => false,
            },
            Ok(()) = seen.changed(), if !room => true,
        };
        if !ok {
            return;
        }
    }
}

/// Stops counting a screen as a DJ decks watcher when it goes away.
struct DecksWatch(std::sync::Arc<crate::decks::Decks>, bool);
impl Drop for DecksWatch {
    fn drop(&mut self) {
        if self.1 {
            self.0.watch(false);
        }
    }
}

/// `{cmd: "decks_watch", on}`: Some(on) when the request is this one. No
/// reply; the feed follows as `{type: "decks"}` messages.
fn decks_watch(text: &str) -> Option<bool> {
    if !text.contains("decks_watch") {
        return None;
    }
    let raw: Value = serde_json::from_str(text).ok()?;
    (raw.get("cmd")? == "decks_watch")
        .then(|| raw.get("on").and_then(Value::as_bool).unwrap_or(false))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// `identify`, `popup_to` and the devices, and the rights check for everything else:
/// Some(reply) when the request is answered here.
fn screen_command(state: &AppState, client: u64, text: &str) -> Option<Value> {
    let raw: Value = serde_json::from_str(text).ok()?;
    let id = raw.get("id").cloned().unwrap_or(Value::Null);
    let ok = |data: Value| Some(json!({ "type": "reply", "id": id, "ok": true, "data": data }));
    let cmd = raw.get("cmd").and_then(Value::as_str).unwrap_or("");
    // Lock order: engine, then clients.
    let mut engine = crate::engine::lock(&state.engine);
    let mut clients = state.clients.lock().unwrap();
    match cmd {
        // `input_claim {on, take, cmdline}`: this screen wants controller
        // keys and encoders or lets them go; one screen acts on them (see
        // Engine::claim_input). `cmdline`: it shows a command line, so it
        // can get the command keys when the owner has none
        // (Engine::input_keys). Replies with this screen's client id and
        // the owner now.
        "input_claim" => {
            clients.get(&client)?;
            let flag = |k: &str| raw.get(k).and_then(Value::as_bool).unwrap_or(false);
            engine.claim_input(client, flag("on"), flag("take"));
            engine.set_cmdline(client, flag("cmdline"));
            ok(
                json!({ "client": client, "owner": engine.input_owner(), "keys": engine.input_keys() }),
            )
        }
        "identify" => {
            let c = clients.get_mut(&client)?;
            c.screen = raw
                .get("screen")
                .and_then(Value::as_u64)
                .map(|n| n.min(999) as u16);
            c.device = raw
                .get("device")
                .and_then(Value::as_str)
                .unwrap_or("")
                .chars()
                .take(40)
                .collect();
            c.key = raw
                .get("key")
                .and_then(Value::as_str)
                .filter(|k| !k.is_empty() && k.len() <= 64)
                .map(Into::into);
            if let Some(key) = &c.key {
                let d = engine.station.devices.entry(key.clone()).or_default();
                d.kind = c.device.clone();
                d.seen = unix_now();
                engine.save_station();
            }
            ok(json!({ "local": c.local, "client": c.id }))
        }
        // `popup_to {screen, what}`: a pop-up this screen opened goes to
        // another screen (Configure display > Pop-ups). Every browser on
        // that screen number gets `{type: "popup", to, what}`; the reply says
        // how many there are, so with none the sender opens it itself.
        "popup_to" => {
            let to = raw
                .get("screen")
                .and_then(Value::as_u64)
                .map(|n| n.min(999) as u16);
            let delivered = clients
                .values()
                .filter(|c| c.id != client && to.is_some() && c.screen == to)
                .count();
            if delivered > 0 {
                let msg = json!({ "type": "popup", "to": to, "what": raw.get("what").cloned().unwrap_or(Value::Null) });
                let _ = state.events.send(msg.to_string());
            }
            ok(json!({ "delivered": delivered }))
        }
        "list_devices" => ok(device_list(&engine.station, &clients)),
        _ => {
            let c = clients.get(&client)?;
            let rights = rights_of(&engine.station, c);
            match crate::rights::check(rights, &raw, c.screen) {
                // `set_device {device, name, rights}`, `forget_device {device}`: Menu > Devices.
                Ok(()) if cmd == "set_device" || cmd == "forget_device" => {
                    let key = raw.get("device").and_then(Value::as_str).unwrap_or("");
                    if cmd == "forget_device" {
                        if clients.values().any(|c| c.key.as_deref() == Some(key)) {
                            return Some(
                                json!({ "type": "reply", "id": id, "ok": false, "error": "It is connected" }),
                            );
                        }
                        engine.station.devices.remove(key);
                    } else if let Some(d) = engine.station.devices.get_mut(key) {
                        if let Some(n) = raw.get("name").and_then(Value::as_str) {
                            d.name = n.trim().chars().take(40).collect();
                        }
                        if let Some(r) = raw.get("rights") {
                            d.rights = serde_json::from_value(r.clone()).unwrap_or(d.rights);
                        }
                    }
                    engine.save_station();
                    ok(device_list(&engine.station, &clients))
                }
                Ok(()) => None,
                Err(err) => Some(json!({ "type": "reply", "id": id, "ok": false, "error": err })),
            }
        }
    }
}

/// Controllers a screen reads in its browser (Web MIDI, WebHID):
/// `remote_devices {midi: [port names], hid: [[vendor, product]]}` says
/// which (replies with the HID devices' names), `midi_in {device, data}` and
/// `hid_in {device, report}` forward their input without a reply. Feedback
/// comes back as `{type: "midi_out"}` / `{type: "hid_out"}`.
/// Some(reply or none) when the request is one of these.
fn controller_command(
    client: u64,
    text: &str,
    to_screen: &tokio::sync::mpsc::UnboundedSender<Value>,
) -> Option<Option<Value>> {
    if !(text.contains("\"midi_in\"")
        || text.contains("\"hid_in\"")
        || text.contains("\"remote_devices\""))
    {
        return None;
    }
    let raw: Value = serde_json::from_str(text).ok()?;
    let bytes = |key: &str| -> Vec<u8> {
        raw.get(key)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .take(4096)
                    .filter_map(|v| v.as_u64().and_then(|b| u8::try_from(b).ok()))
                    .collect()
            })
            .unwrap_or_default()
    };
    let device = raw.get("device").and_then(Value::as_str).unwrap_or("");
    match raw.get("cmd").and_then(Value::as_str)? {
        "midi_in" => {
            crate::input::remote_midi(client, device, bytes("data"));
            Some(None)
        }
        "hid_in" => {
            crate::input::remote_hid(client, device, &bytes("report"));
            Some(None)
        }
        "remote_devices" => {
            let midi: Vec<String> = raw
                .get("midi")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .take(64)
                        .map(|s| s.chars().take(80).collect())
                        .collect()
                })
                .unwrap_or_default();
            let hid: Vec<(u16, u16)> = raw
                .get("hid")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .take(16)
                        .filter_map(|d| {
                            let n =
                                |i: usize| d.get(i)?.as_u64().and_then(|v| u16::try_from(v).ok());
                            Some((n(0)?, n(1)?))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let names = crate::input::set_remote(client, &midi, &hid, Some(to_screen));
            let id = raw.get("id").cloned().unwrap_or(Value::Null);
            Some(Some(
                json!({ "type": "reply", "id": id, "ok": true, "data": { "hid": names } }),
            ))
        }
        _ => None,
    }
}

/// Library commands: they can take seconds (downloads).
fn is_slow(text: &str) -> bool {
    text.contains("library_") || text.contains("import_gdtf")
}

/// Like [`handle`], but also runs library commands.
pub async fn handle_async(state: &AppState, text: &str) -> Value {
    let raw: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return handle(state, text),
    };
    if !crate::library::is_library_command(&raw) {
        return handle(state, text);
    }
    let id = raw.get("id").cloned().unwrap_or(Value::Null);
    let cmd: crate::library::LibraryCommand = match serde_json::from_value(raw) {
        Ok(c) => c,
        Err(e) => {
            return json!({ "type": "reply", "id": id, "ok": false, "error": format!("bad command: {e}") })
        }
    };
    match crate::library::run(state, cmd).await {
        Ok(data) => json!({ "type": "reply", "id": id, "ok": true, "data": data }),
        Err(err) => json!({ "type": "reply", "id": id, "ok": false, "error": err }),
    }
}

/// Keys that hold a time in seconds (or a phaser step length) anywhere in a
/// command, its edits or a whole show: they must not be negative.
const TIME_KEYS: &[&str] = &["fade", "delay", "off_fade", "seconds", "length"];

/// Checks the numbers in a command before it reaches the engine: a typo
/// such as `Fade -3` or a huge value is refused with a clear error instead
/// of making a cue snap or a fade never end.
pub fn check_numbers(v: &Value) -> Result<(), String> {
    fn walk(v: &Value, key: Option<&str>) -> Result<(), String> {
        match v {
            Value::Number(n) => {
                let x = n.as_f64().unwrap_or(0.0);
                let name = key.unwrap_or("value");
                if !x.is_finite() || x.abs() > f32::MAX as f64 {
                    return Err(format!("{name} {x} is out of range"));
                }
                if key.is_some_and(|k| TIME_KEYS.contains(&k)) {
                    if x < 0.0 {
                        return Err(format!("{name} cannot be negative ({x})"));
                    }
                    if x > 86_400.0 {
                        return Err(format!("{name} {x} is too large"));
                    }
                }
                Ok(())
            }
            Value::Array(a) => a.iter().try_for_each(|x| walk(x, key)),
            Value::Object(o) => o.iter().try_for_each(|(k, x)| walk(x, Some(k))),
            _ => Ok(()),
        }
    }
    walk(v, None)
}

pub fn handle(state: &AppState, text: &str) -> Value {
    let raw: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => {
            return json!({ "type": "reply", "id": null, "ok": false, "error": format!("bad json: {e}") })
        }
    };
    let id = raw.get("id").cloned().unwrap_or(Value::Null);
    if let Err(e) = check_numbers(&raw) {
        return json!({ "type": "reply", "id": id, "ok": false, "error": format!("bad command: {e}") });
    }
    let cmd: Command = match serde_json::from_value(raw) {
        Ok(c) => c,
        Err(e) => {
            return json!({ "type": "reply", "id": id, "ok": false, "error": format!("bad command: {e}") })
        }
    };
    if matches!(cmd, Command::Ping) {
        return json!({ "type": "reply", "id": id, "ok": true, "data": null });
    }
    let reads = matches!(
        cmd,
        Command::GetShow
            | Command::GetState
            | Command::ListVersions { .. }
            | Command::ListShows
            | Command::ListInterfaces
    );
    let result = crate::engine::lock(&state.engine).apply(cmd);
    if !reads {
        state.changed.notify_one();
    }
    match result {
        Ok(data) => json!({ "type": "reply", "id": id, "ok": true, "data": data }),
        Err(err) => json!({ "type": "reply", "id": id, "ok": false, "error": err }),
    }
}

fn yes() -> bool {
    true
}

fn one_f32() -> f32 {
    1.0
}

/// One colour wheel slot: the wheel's attribute and the slot's value.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct SlotPick {
    pub attribute: Attribute,
    pub value: f32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{lock, Engine};
    use pult_core::sample::sample_show;
    use pult_core::showfile::ShowStore;
    use std::sync::{Arc, Mutex};
    use std::time::Instant;
    use tokio_tungstenite::tungstenite::Message as Msg;

    async fn serve(name: &str) -> (AppState, std::net::SocketAddr) {
        let dir = std::env::temp_dir().join(format!("pultd-api-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let engine = Engine::new(sample_show(), ShowStore::new(dir.join("shows")), None);
        let state = AppState {
            clients: Default::default(),
            engine: Arc::new(Mutex::new(engine)),
            events: broadcast::channel(64).0,
            snapshot: Default::default(),
            changed: Default::default(),
            frames: broadcast::channel(crate::output::FRAMES_KEPT).0,
            library: Arc::new(pult_library::Library::new(dir.join("library"))),
            decks: crate::decks::Decks::new(),
            ui: None,
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = router(state.clone(), None)
            .into_make_service_with_connect_info::<std::net::SocketAddr>();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (state, addr)
    }

    /// A tap shows at once, a moving fader doesn't flood the screens, and
    /// the whole show still goes out at most once per beat.
    #[tokio::test(start_paused = true)]
    async fn commands_show_before_the_next_beat() {
        let (state, _) = serve("prompt").await;
        let mut events = state.events.subscribe();
        let mut snapshot = state.snapshot.subscribe();
        tokio::spawn(broadcaster(state.clone()));
        snapshot.changed().await.unwrap();
        assert!(events.recv().await.unwrap().contains("\"show\""));
        let run = |cmd: Value| assert_eq!(handle(&state, &cmd.to_string())["ok"], true);
        let select = |f: u32| json!({ "cmd": "select", "fixtures": [f], "mode": "replace" });
        let now = tokio::time::Instant::now;

        tokio::time::sleep(Duration::from_millis(105)).await;
        snapshot.borrow_and_update();
        let tapped = now();
        run(select(2));
        snapshot.changed().await.unwrap();
        assert!(tapped.elapsed() < Duration::from_millis(3));
        let v: Value = serde_json::from_str(&snapshot.borrow_and_update()).unwrap();
        assert_eq!(v["state"]["programmer"]["selection"], json!([2]));

        // Commands every 5 ms for a second.
        let mut sent = 0;
        for n in 0..200 {
            run(select(1 + n % 2));
            tokio::time::sleep(Duration::from_millis(5)).await;
            sent += snapshot.has_changed().unwrap() as u32;
            snapshot.borrow_and_update();
        }
        assert!((25..=35).contains(&sent), "{sent} snapshots in a second");

        // Show changes every 5 ms.
        for n in 0..200 {
            run(json!({ "cmd": "set_ui", "key": "test", "value": n }));
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let mut shows = 0;
        while events.try_recv().is_ok() {
            shows += 1;
        }
        assert!((20..=26).contains(&shows), "{shows} shows in a second");
    }

    /// A page too busy to take snapshots in: it gets no more of them until
    /// it says so, though its browser answers pings.
    #[tokio::test]
    async fn a_busy_page_gets_no_backlog() {
        let (state, addr) = serve("busy").await;
        let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws"))
            .await
            .unwrap();
        ws.next().await.unwrap().unwrap();
        let mut got = 0;
        for confirm in [true, false, false, false, false, false, true] {
            state.snapshot.send_replace("{}".into());
            // Reading also answers pings.
            while let Ok(msg) = tokio::time::timeout(Duration::from_millis(50), ws.next()).await {
                got += matches!(msg.unwrap().unwrap(), Msg::Text(_)) as u32;
            }
            if confirm {
                ws.send(Msg::text(SEEN)).await.unwrap();
            }
        }
        assert_eq!(got, 3, "one confirmed, two on the way, then none");
        let next = tokio::time::timeout(Duration::from_secs(1), async {
            while !matches!(ws.next().await.unwrap().unwrap(), Msg::Text(_)) {}
        });
        next.await.expect("the newest one once it has room");
    }

    /// A 3D window gets every frame, one-frame flashes too; a still stage
    /// sends nothing new for a second.
    #[tokio::test]
    async fn a_3d_window_gets_every_frame() {
        let (state, addr) = serve("frames").await;
        let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/frames"))
            .await
            .unwrap();
        while state.frames.receiver_count() == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let levels = [0u8, 255, 0, 0, 0, 255, 0];
        for (n, level) in levels.into_iter().enumerate() {
            let mut frame = (n as f64).to_le_bytes().to_vec();
            frame.extend([1, 0, level]);
            state.frames.send(frame.into()).unwrap();
        }
        let mut got = Vec::new();
        while let Ok(msg) = tokio::time::timeout(Duration::from_millis(100), ws.next()).await {
            let data = msg.unwrap().unwrap().into_data();
            got.push(data[10]);
        }
        assert_eq!(got, [0, 255, 0, 255, 0]);
        drop(ws);
        for _ in 0..100 {
            if state.frames.receiver_count() == 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("a closed 3D window still gets frames");
    }

    /// A tablet that doesn't keep up: its taps still work at once, and the
    /// replies don't wait behind a backlog of snapshots.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_slow_screen_still_gets_its_taps_through() {
        let (state, addr) = serve("slow").await;
        let (ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws"))
            .await
            .unwrap();
        let (mut tx, mut rx) = ws.split();
        let hello = rx.next().await.unwrap().unwrap();
        assert!(hello.to_text().unwrap().contains("\"hello\""));

        // Large snapshots nobody reads for a while.
        let pushes = state.clone();
        tokio::spawn(async move {
            for n in 0u64.. {
                let text = json!({ "type": "state", "n": n, "pad": "x".repeat(1_000_000) });
                pushes.snapshot.send_replace(text.to_string().into());
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        });
        tokio::time::sleep(Duration::from_millis(1000)).await;

        tx.send(Msg::text(
            json!({ "id": 7, "cmd": "go", "sequence": 1 }).to_string(),
        ))
        .await
        .unwrap();
        let tapped = Instant::now();
        while !lock(&state.engine).state.playbacks.contains_key(&1) {
            assert!(
                tapped.elapsed() < Duration::from_millis(500),
                "the tap waits for the screen to read"
            );
            tokio::time::sleep(Duration::from_millis(5)).await;
        }

        // It reads again: the reply is there after what was on the way.
        let mut old = 0;
        loop {
            let msg = tokio::time::timeout(Duration::from_secs(5), rx.next())
                .await
                .expect("a reply")
                .unwrap()
                .unwrap();
            let Msg::Text(t) = msg else { continue };
            if t.contains("\"reply\"") {
                break;
            }
            old += 1;
        }
        assert!(old <= IN_FLIGHT + 1, "{old} snapshots before the reply");

        // Keeping up again, it gets new snapshots.
        let mut last = 0;
        for _ in 0..10 {
            let msg = rx.next().await.unwrap().unwrap();
            let Msg::Text(t) = msg else { continue };
            let v: Value = serde_json::from_str(&t).unwrap();
            let n = v["n"].as_u64().unwrap();
            assert!(n > last, "newer each time");
            last = n;
        }
    }

    #[tokio::test]
    async fn a_screen_that_leaves_is_forgotten() {
        let (state, addr) = serve("leave").await;
        let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws"))
            .await
            .unwrap();
        ws.next().await.unwrap().unwrap();
        ws.send(Msg::text(
            json!({ "cmd": "decks_watch", "on": true }).to_string(),
        ))
        .await
        .unwrap();
        ws.send(Msg::text(
            json!({ "id": 1, "cmd": "list_devices" }).to_string(),
        ))
        .await
        .unwrap();
        ws.next().await.unwrap().unwrap();
        assert_eq!(state.clients.lock().unwrap().len(), 1);
        drop(ws);
        for _ in 0..100 {
            if state.clients.lock().unwrap().is_empty() && state.events.receiver_count() == 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("still counted as connected");
    }
}
