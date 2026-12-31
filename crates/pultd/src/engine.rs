//! The engine: show + runtime state + clock, behind one mutex. Every command
//! from any client goes through [`Engine::apply`], so controllers, the web UI
//! and tests all drive the console the same way.

use crate::api::{Command, ExecRef};
use pult_core::edit::{Renumber, StoreMode};
use pult_core::model::{Assignment, SpeedMasterId, SPEED_MASTERS};
use pult_core::showfile::{ShowStore, VersionInfo};
use pult_core::state::{self, EngineState};
use pult_core::{ExecutorId, FixtureId, Frame, SequenceId, Show};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub type Shared = Arc<Mutex<Engine>>;

/// Locks the engine even if a thread panicked while holding it. Engine
/// methods undo a command that panics, so the data is consistent.
pub fn lock(engine: &Shared) -> std::sync::MutexGuard<'_, Engine> {
    engine.lock().unwrap_or_else(|poisoned| {
        engine.clear_poison();
        poisoned.into_inner()
    })
}

fn panic_message(panic: &Box<dyn std::any::Any + Send>) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

/// How often the autosave is checked; it is written only when the show or
/// runtime state changed.
const AUTOSAVE_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

/// Writes `autosave.json` in the background. The engine lock is held only
/// to serialize; the file is written outside it.
pub fn spawn_autosave(engine: Shared, store: ShowStore) {
    std::thread::Builder::new()
        .name("autosave".into())
        .spawn(move || {
            let mut failing = false;
            loop {
                std::thread::sleep(AUTOSAVE_EVERY);
                let json = match engine.lock() {
                    Ok(mut e) => e.autosave_json(),
                    Err(_) => return,
                };
                let Some(json) = json else { continue };
                match store.write_autosave(&json) {
                    Ok(()) => failing = false,
                    Err(err) => {
                        // Try again next time even if nothing changes.
                        if let Ok(mut e) = engine.lock() {
                            e.autosaved = None;
                        }
                        if !failing {
                            tracing::error!("autosave failed: {err}");
                        }
                        failing = true;
                    }
                }
            }
        })
        .expect("autosave thread");
}

pub struct Engine {
    pub show: Show,
    /// Cues whose cooked lines no longer match their recipes, kept out of
    /// date on purpose (the user chose Keep). Runtime only: worked out
    /// again from the show after every change.
    pub stale_cues: Vec<pult_core::cook::StaleCue>,
    /// When an ingredient change leaves cues out of date: true = keep them
    /// so the console can ask (Update all / Choose / Keep), false = update
    /// them all at once, the way Pult behaved before cooked cues.
    pub ask_recook: bool,
    pub state: EngineState,
    pub store: ShowStore,
    /// Knows the size and light of types that were imported before shows
    /// kept them; what it said is remembered per type.
    library: Option<std::sync::Arc<pult_library::Library>>,
    looks: std::collections::BTreeMap<String, Option<pult_core::FixtureLook>>,
    pictures: std::collections::BTreeMap<String, Option<pult_core::FixtureType>>,
    /// Version the current show was loaded from or last saved as.
    pub version: Option<u32>,
    /// Unsaved changes since `version`.
    pub dirty: bool,
    /// Bumped on every show change so clients know to refetch it.
    pub show_rev: u64,
    pub last_frame: Option<Frame>,
    /// What the console would show with the programmer (and Preview) in
    /// place, while Blind or Preview is on; the stage gets `last_frame`.
    pub blind_fixtures: Option<pult_core::FixtureValues>,
    /// [`pult_core::Frame::programming`] of the blind frame.
    pub blind_programming: Option<pult_core::FixtureValues>,
    pub stats: OutputStats,
    /// station.json (output switch, lock password); read at start.
    pub station: crate::station::Station,
    /// Renders in a row that panicked (watchdog, see `frame`).
    render_failures: u32,
    /// Menu > Configure display open on all screens (Command::DisplayConfig).
    pub display_config: bool,
    /// Lock pop-up: screens locked (Command::Lock); controls live in
    /// `input.locked`.
    pub lock_screens: bool,
    /// Wrong lock passwords in a row, and the engine time they may try again.
    lock_wrong: (u32, f64),
    /// Screens (WebSocket client ids) that asked to take controller keys
    /// and encoders, oldest first. Only the newest one acts on them, so two
    /// screens never run a turn twice (`input_claim`, snapshot `input_owner`).
    pub input_claims: Vec<u64>,
    /// Screens that show a command line (`input_claim` cmdline), by
    /// connection order: command keys go to one of them when the screen
    /// that takes the encoders has none (Engine::input_keys).
    pub cmdline_screens: Vec<u64>,
    /// Tests: make the next command ("apply") or every render ("frame")
    /// panic.
    #[cfg(test)]
    pub crash: Option<&'static str>,
    /// Per-cue resolved values, shared with EngineState so cue starts
    /// reuse what frames already computed. Cleared when show_rev moves.
    pub render_cache: pult_core::render::SharedCache,
    /// Steps Oops takes back, newest last.
    pub history: Vec<Step>,
    /// Pool moves and fixture renumberings of the command being applied.
    moves: Vec<Follow>,
    /// Set by `set_ui`: the show changed, but not in a way Oops undoes.
    ui_changed: bool,
    /// Last phaser put and when: a run of puts on the same phaser (a drag
    /// in the phaser editor) is one Oops step.
    /// Last editor drag put ((0, preset) or (1, shape)), for one Oops step per run of drags.
    last_phaser_put: Option<((u8, u32), Instant)>,
    start: Instant,
    /// Added to the clock: the engine time a restored autosave was at.
    clock_offset: f64,
    /// Engine time of the last rendered output frame.
    last_frame_at: Option<f64>,
    /// What the last autosave held (show_rev, version, dirty, state
    /// JSON): unchanged state is not written again.
    autosaved: Option<(u64, Option<u32>, bool, Vec<u8>)>,
    /// Controller input: pickup, learn and feedback state.
    pub input: pult_core::input::InputRuntime,
    /// MIDI ports found on this machine.
    pub midi_ports: Vec<crate::input::MidiPort>,
    /// USB HID controllers bridged to MIDI.
    pub hid_ports: Vec<crate::input::MidiPort>,
    /// Controllers screens read in their browser, by screen (client id).
    pub remote_ports: Vec<(u64, crate::input::MidiPort)>,
    /// Command keys and encoder turns from controllers, for the UI.
    pub screen_events: Vec<pult_core::input::ScreenEvent>,
    /// Why DMX input is not listening, if it is not.
    pub input_error: Option<String>,
    /// The Ableton Link session pultd listens to (see `link.rs`).
    pub link: crate::link::LinkStatus,
}

/// Puts on the same phaser closer together than this are one Oops step.
const COALESCE: std::time::Duration = std::time::Duration::from_millis(1500);

const HISTORY: usize = 100;

#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct OutputStats {
    pub frames: u64,
    pub packets_sent: u64,
    pub send_errors: u64,
    /// Worst lateness of a frame against its deadline in the last second.
    pub max_late_ms: f64,
    pub fps: f64,
    /// Local IPv4 output is sent from ("0.0.0.0" = OS default).
    pub interface: String,
    /// Why the configured interface is not in use, if it is not.
    pub interface_error: Option<String>,
    /// UDP source port of Art-Net: 6454 while ArtPoll replies are on,
    /// otherwise an ephemeral port so other software can have 6454.
    pub artnet_source_port: u16,
    /// Listening for ArtPoll on UDP 6454 (show setting `artpoll_reply`).
    pub artpoll_listening: bool,
    pub artpoll_error: Option<String>,
    /// This machine's sACN CID, as a UUID string.
    pub sacn_cid: String,
    /// Command-line flags that override the show's output settings.
    pub overrides: OutputOverrides,
    /// Last time the engine crashed and recovered (render watchdog).
    pub engine_error: Option<String>,
    /// The output has been sending the same frame because the engine has
    /// not produced a new one for this long (seconds); 0 when healthy.
    pub stalled_s: f64,
}

/// Snapshot `output`: live stats and the output switch side by side.
#[derive(serde::Serialize)]
struct OutputView<'a> {
    #[serde(flatten)]
    stats: &'a OutputStats,
    #[serde(flatten)]
    switch: &'a crate::output_switch::OutputSetting,
}

#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct OutputOverrides {
    pub artnet_dest: Option<String>,
    pub interface: Option<String>,
    pub no_sacn: bool,
}

impl Engine {
    pub fn new(show: Show, store: ShowStore, version: Option<u32>) -> Engine {
        let station = crate::station::Station::load(store.root());
        let mut e = Engine {
            show,
            stale_cues: Vec::new(),
            ask_recook: false,
            state: EngineState::default(),
            store,
            library: None,
            looks: Default::default(),
            pictures: Default::default(),
            version,
            dirty: version.is_none(),
            show_rev: 1,
            last_frame: None,
            blind_fixtures: None,
            blind_programming: None,
            stats: OutputStats::default(),
            station,
            render_failures: 0,
            display_config: false,
            lock_screens: false,
            lock_wrong: (0, 0.0),
            input_claims: Vec::new(),
            cmdline_screens: Vec::new(),
            #[cfg(test)]
            crash: None,
            render_cache: Default::default(),
            history: Vec::new(),
            moves: Vec::new(),
            ui_changed: false,
            last_phaser_put: None,
            start: Instant::now(),
            clock_offset: 0.0,
            last_frame_at: None,
            autosaved: None,
            input: Default::default(),
            midi_ports: Vec::new(),
            hid_ports: Vec::new(),
            remote_ports: Vec::new(),
            screen_events: Vec::new(),
            input_error: None,
            link: Default::default(),
        };
        e.recook();
        e
    }

    /// After a show change: cooks new and edited cue lines, and works out
    /// which cues an ingredient change left out of date (see
    /// [`pult_core::cook`]). Without `ask_recook` those are updated at once.
    fn recook(&mut self) {
        let mut stale = self.show.refresh_cooked();
        if !self.ask_recook && !stale.is_empty() {
            self.show.update_cooked(None);
            stale.clear();
        }
        self.stale_cues = stale;
        self.render_cache.invalidate();
    }

    /// Engine time in seconds; the only clock the render ever sees.
    pub fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64() + self.clock_offset
    }

    /// The autosave file contents if the show or runtime state changed
    /// since the last call, else None. Cheap when nothing changed: only
    /// the (small) runtime state is serialized to compare.
    pub fn autosave_json(&mut self) -> Option<Vec<u8>> {
        let state = serde_json::to_vec(&self.state).ok()?;
        // A Save changes only version and dirty; it must be written too.
        let key = (self.show_rev, self.version, self.dirty);
        if let Some((rev, version, dirty, last)) = &self.autosaved {
            if (*rev, *version, *dirty) == key && *last == state {
                return None;
            }
        }
        let json = serde_json::to_vec(&pult_core::showfile::AutosaveRef {
            based_on: self.version,
            dirty: self.dirty,
            clock: self.now(),
            state: &self.state,
            show: &self.show,
            runtime: self.state.playback_runtime(),
        })
        .ok()?;
        self.autosaved = Some((key.0, key.1, key.2, state));
        Some(json)
    }

    pub fn set_library(&mut self, library: std::sync::Arc<pult_library::Library>) {
        self.library = Some(library);
        self.fill_looks();
    }

    /// Reads this type from the library again: it was just saved there anew.
    pub fn library_changed(&mut self, id: &str) {
        self.looks.remove(id);
        self.pictures.remove(id);
    }

    /// Gives fixture types without a look (3D window) the library's, and all
    /// of them its gobo pictures.
    fn fill_looks(&mut self) {
        let Some(lib) = &self.library else { return };
        for t in self
            .show
            .fixture_types
            .iter_mut()
            .filter(|t| t.look.is_none())
        {
            t.look = *self
                .looks
                .entry(t.id.clone())
                .or_insert_with(|| lib.look(&t.id));
        }
        for t in self.show.fixture_types.iter_mut() {
            if !t.has_gobos() {
                continue;
            }
            if let Some(from) = self
                .pictures
                .entry(t.id.clone())
                .or_insert_with(|| lib.pictures(&t.id))
            {
                t.take_pictures(from);
            }
        }
    }

    /// Comes back to where an autosave left off: show, programmer, running
    /// cues (their fades carry on), masters, Blind and so on. Oops history
    /// is not kept.
    pub fn restore(&mut self, a: pult_core::showfile::Autosave) {
        self.show = a.show;
        self.state = a.state;
        self.state.restore_playback_runtime(a.runtime);
        self.version = a.based_on;
        self.dirty = a.dirty;
        self.history.clear();
        self.clock_offset = 0.0;
        self.clock_offset = (a.clock - self.now()).max(0.0);
        self.show_rev += 1;
        self.recook();
        self.state.render_cache = Some(self.render_cache.clone());
    }

    /// One output frame: advance triggers, then render.
    /// While Freeze is on the last frame is sent again.
    ///
    /// Watchdog: if rendering panics, the last good frame goes out again
    /// and the engine recovers: first from the autosave on disk (at most a
    /// second old), then, if it still fails, by dropping the runtime state
    /// (running cues, programmer) and keeping the show.
    pub fn frame(&mut self) -> Frame {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.frame_inner()));
        match result {
            Ok(f) => {
                self.render_failures = 0;
                f
            }
            Err(panic) => {
                let msg = panic_message(&panic);
                self.render_failures += 1;
                self.render_cache.invalidate();
                match self.render_failures {
                    1 => {
                        tracing::error!("render crashed ({msg}); restoring the autosave, output holds the last frame");
                        if let Ok(Some(a)) = self.store.read_autosave() {
                            if a.show.name == self.show.name {
                                self.restore(a);
                            }
                        }
                    }
                    2 => {
                        tracing::error!("render crashed again ({msg}); dropping running cues and programmer, output holds the last frame");
                        self.state = EngineState::default();
                    }
                    3 => tracing::error!(
                        "render keeps crashing ({msg}); output holds the last frame"
                    ),
                    _ => {}
                }
                self.stats.engine_error = Some(format!("render crashed: {msg}"));
                self.last_frame.clone().unwrap_or_else(|| Frame {
                    universes: Default::default(),
                    fixtures: Default::default(),
                    programming: Default::default(),
                })
            }
        }
    }

    /// Store with Source Output: a programmer holding what the stage shows
    /// now for the selection (with its cells), or for every fixture.
    fn store_source(&self, output: bool) -> Option<EngineState> {
        let frame = self.last_frame.as_ref().filter(|_| output)?;
        let sel = self.state.programmer.active_selection();
        let wanted = |f: &FixtureId| sel.is_empty() || sel.contains(f) || sel.contains(&f.main());
        let mut st = self.state.clone();
        st.programmer = pult_core::state::Programmer {
            selection: sel.clone(),
            values: (frame.fixtures.iter())
                .filter(|(f, _)| wanted(f))
                .map(|(f, v)| (*f, v.clone()))
                .collect(),
            ..Default::default()
        };
        Some(st)
    }

    fn frame_inner(&mut self) -> Frame {
        #[cfg(test)]
        if self.crash == Some("frame") {
            panic!("test crash in render");
        }
        let now = self.now();
        let blind = self.state.blind || self.state.preview.is_some();
        if self.state.freeze {
            if let Some(f) = &self.last_frame {
                if blind {
                    let st = self.state.blind_state(&self.show);
                    self.blind_fixtures = Some(pult_core::render::resolve(&self.show, &st, now));
                }
                return f.clone();
            }
        }
        self.attach_cache();
        // Time since the last frame: phasers show a peak they passed in it.
        self.state.frame_span = self
            .last_frame_at
            .map(|t| (now - t).clamp(0.0, 0.1))
            .unwrap_or(0.0);
        self.last_frame_at = Some(now);
        let phasers = self.state.running_phasers(&self.show, now);
        self.state.tick(&self.show, now);
        if !self.state.playbacks.is_empty() || !phasers.is_empty() {
            self.state.end_phasers(&self.show, phasers, now);
        }
        let blind_sel = blind.then(|| {
            let st = self.state.blind_state(&self.show);
            pult_core::render::resolve_selected(&self.show, &st, now)
        });
        (self.blind_fixtures, self.blind_programming) = match blind_sel {
            Some((f, p)) => (Some(f), Some(p)),
            None => (None, None),
        };
        let mut cache = self.render_cache.lock();
        pult_core::render_cached(&self.show, &self.state, now, &mut cache, self.show_rev)
    }

    /// Resolved cues are kept between frames and shared with Go commands;
    /// they belong to one show revision, so every show change drops them.
    fn attach_cache(&mut self) {
        self.render_cache.lock().check(self.show_rev);
        if self.state.render_cache.is_none() {
            self.state.render_cache = Some(self.render_cache.clone());
        }
    }

    /// One value from a controller.
    /// A controller was plugged in (or found at start): a show with no
    /// bindings for it gets its profile's default layout, if it has one.
    pub fn device_connected(&mut self, device: &str) {
        if self.show.input.bindings.iter().any(|b| b.device == device) {
            // A show from before rings: add the ring pads and pads mode key.
            // Once only: the device then has a ring, so ring bindings
            // removed on purpose stay removed.
            let has_ring = self.show.input.rings.iter().any(|r| r.device == device);
            if let (Some(p), false) = (pult_core::input::profile_for(device), has_ring) {
                let add = p.missing_ring_bindings(device, &self.show.input.bindings);
                if !add.is_empty() {
                    tracing::info!("{device}: added pads mode and ring pads");
                    self.show.input.bindings.extend(add);
                    let first = self.show.input.first();
                    self.show
                        .input
                        .put_ring(pult_core::input::Ring::new(device, first));
                    self.show_changed();
                }
            }
            // Once: faders bound to executors 1-4 as in the old layout
            // follow the ring (marked done by the ring's `faders`).
            let mut ring = self.show.input.ring(device);
            if ring.faders.is_none() {
                if let Some(p) = pult_core::input::profile_for(device) {
                    if p.upgrade_ring_faders(device, &mut self.show.input.bindings) > 0 {
                        tracing::info!("{device}: faders follow the ring");
                        ring.faders = Some(1);
                        self.show.input.put_ring(ring);
                        self.show_changed();
                    }
                }
            }
            return;
        }
        let Some(p) = pult_core::input::profile_for(device) else {
            return;
        };
        let defaults = p.default_bindings(device);
        if defaults.is_empty() {
            return;
        }
        tracing::info!("{device}: default layout of {}", p.name);
        self.show.input.bindings.extend(defaults);
        self.show_changed();
    }

    pub fn input_event(&mut self, ev: &pult_core::input::InputEvent) {
        let now = self.now();
        let state_backup = self.state.clone();
        let rates = self.state.phaser_rates(&self.show);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.input.event(
                &self.show,
                &self.show.input.bindings,
                &mut self.state,
                ev,
                now,
            )
        }));
        match result {
            Ok(evs) => {
                self.state.rebase_phaser_clocks(&rates, &self.show, now);
                self.screen_events.extend(evs);
                self.apply_ring_moves();
            }
            Err(panic) => {
                tracing::error!(
                    "controller input crashed and was undone: {}",
                    panic_message(&panic)
                );
                self.state = state_backup;
            }
        }
    }

    /// Ring moves asked for by controller keys.
    fn apply_ring_moves(&mut self) {
        let moves = std::mem::take(&mut self.input.ring_moves);
        if moves.is_empty() {
            return;
        }
        let grid = self.show.input.grid();
        let first = self.show.input.first();
        for (device, cols, rows) in moves {
            let mut r = self.show.input.ring(&device);
            r.origin = r.moved(cols as i32, rows as i32, grid, first);
            self.show.input.put_ring(r.tidy(grid, first));
        }
        // A console setting, not an edit: saved, no Oops.
        self.dirty = true;
        self.show_rev += 1;
    }

    /// Stick encoders and controller feedback; `outputs` says which
    /// devices can take feedback.
    pub fn input_tick(
        &mut self,
        dt: f32,
        outputs: &dyn Fn(&str) -> bool,
    ) -> Vec<pult_core::input::Feedback> {
        let (screen, fb) = self.input.tick(
            &self.show,
            &self.show.input.bindings,
            &self.state,
            dt,
            outputs,
        );
        self.screen_events.extend(screen);
        fb
    }

    /// Devices for Menu > Surfaces: MIDI ports, anything that sent
    /// input, and devices bindings name that are not here.
    fn input_snapshot(&self) -> Value {
        use pult_core::input::profile_for;
        let now = self.now();
        // A screen's copy of a device first: it is the one that acts.
        let ports: Vec<&crate::input::MidiPort> = self
            .remote_ports
            .iter()
            .map(|(_, p)| p)
            .chain(&self.midi_ports)
            .chain(&self.hid_ports)
            .collect();
        let mut names: Vec<String> = ports.iter().map(|p| p.name.clone()).collect();
        for n in self
            .input
            .seen
            .keys()
            .chain(self.show.input.bindings.iter().map(|b| &b.device))
        {
            if !names.contains(n) {
                names.push(n.clone());
            }
        }
        let devices: Vec<Value> = names
            .iter()
            .map(|n| {
                let port = ports.iter().find(|p| &p.name == n);
                let seen = self.input.seen.get(n);
                let kind = if let Some(p) = port {
                    p.kind
                } else if let Some(s) = seen {
                    s.kind
                } else if n == "Art-Net" || n == "sACN" {
                    "dmx"
                } else if n.to_lowercase().contains("gamepad") || n.contains("STANDARD GAMEPAD") {
                    "gamepad"
                } else {
                    "midi"
                };
                // Gamepads and DMX are online while they send.
                let online =
                    port.is_some_and(|p| p.input) || seen.is_some_and(|s| now - s.last_seen < 5.0);
                json!({
                    "name": n,
                    "kind": kind,
                    "online": online,
                    "output": port.is_some_and(|p| p.output),
                    "remote": port.is_some_and(|p| p.remote),
                    "profile": profile_for(n),
                    "bindings": self.show.input.bindings.iter().filter(|b| &b.device == n).count(),
                    "last_seen": seen.map(|s| now - s.last_seen),
                })
            })
            .collect();
        json!({
            "learning": self.input.learning,
            "editing": self.input.editing(),
            "learned": self.input.learned,
            "devices": devices,
            // Per binding (same order as show.input.bindings): feedback on.
            "feedback": self.show.input.bindings.iter().map(|b| b.feedback_on()).collect::<Vec<_>>(),
            // Devices whose ring pads play now (pads mode on, or no pads mode key).
            "ring_on": self.show.input.rings.iter().filter(|r| !self.show.input.rings_off && self.input.ring_on(&self.show.input.bindings, &r.device)).map(|r| r.device.clone()).collect::<Vec<_>>(),
            "error": self.input_error,
            // Controls that moved in the last 30 s: value and seconds ago (lights them in Menu > Controllers).
            "hw": self.input.hw.iter().filter(|(_, (_, t))| now - t < 30.0)
                .map(|((d, c), (v, t))| json!({ "device": d, "control": c, "value": v, "ago": now - t })).collect::<Vec<_>>(),
        })
    }

    /// The trimmed name for a new show file, if no saved show has it yet.
    fn free_show_name(&self, name: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("a new show needs a name".into());
        }
        let slug = pult_core::showfile::slug(name);
        let shows = self.store.list_shows().map_err(|e| e.to_string())?;
        if shows.iter().any(|s| s.slug == slug) {
            return Err(format!("a show called \"{name}\" already exists"));
        }
        Ok(name.to_string())
    }

    fn show_changed(&mut self) {
        self.fill_looks();
        self.dirty = true;
        self.show_rev += 1;
        // Cue values resolved from the old show are stale from here on,
        // even for a cue started later in this same command.
        self.render_cache.invalidate();
    }

    /// Runs one command. Commands that change the show push the previous
    /// show onto the Oops (undo) stack.
    /// A command that panics is undone (show and runtime state as before
    /// it) and reported as an error; output never sees a half-done change.
    pub fn apply(&mut self, cmd: Command) -> Result<Value, String> {
        self.attach_cache();
        let backup = self.show.clone();
        let state_backup = self.state.clone();
        let rev_before = self.show_rev;
        self.moves.clear();
        // A speed change carries phasers on from where they are.
        let mut rates = self.state.phaser_rates(&self.show);
        let t = self.now();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.apply_cached(cmd, &backup)
        }));
        let result = match result {
            Ok(r) => {
                if self.show_rev != rev_before {
                    self.recook();
                }
                for r in self.moves.iter().filter_map(Follow::renumber) {
                    state::renumber_clocks(&mut rates, &r);
                }
                self.state.rebase_phaser_clocks(&rates, &self.show, t);
                r
            }
            Err(panic) => {
                let msg = panic_message(&panic);
                tracing::error!("command crashed and was undone: {msg}");
                self.show = backup;
                self.state = state_backup;
                self.show_changed();
                Err(format!("internal error, nothing was changed: {msg}"))
            }
        };
        self.attach_cache();
        result
    }

    fn apply_cached(&mut self, cmd: Command, backup: &Show) -> Result<Value, String> {
        #[cfg(test)]
        if self.crash.take() == Some("apply") {
            self.show.name.push_str(" half-changed");
            self.state.grand_master = 0.1;
            panic!("test crash in a command");
        }
        if matches!(cmd, Command::Oops) {
            let step = self.history.pop().ok_or("nothing to undo")?;
            let back: Vec<Follow> = step.moves.iter().rev().map(Follow::back).collect();
            let old = std::mem::replace(&mut self.show, step.show);
            // Views, layouts and settings are no Oops steps: what was done to
            // them since stays. Only what this step itself changed goes back.
            let before = std::mem::replace(&mut self.show.ui, old.ui.clone());
            if let Some(after) = step.layouts {
                if self.show.ui.get("layouts") == Some(&after) {
                    self.show
                        .ui
                        .extend(before.into_iter().filter(|(k, _)| k == "layouts"));
                } else if let Some(l) = self.show.ui.get_mut("layouts") {
                    back.iter()
                        .filter_map(Follow::renumber)
                        .for_each(|r| r.layouts(l));
                }
            }
            self.follow(back);
            self.state.follow_cues(&old, &self.show);
            self.show_changed();
            self.prune_state();
            return Ok(Value::Null);
        }
        let rev = self.show_rev;
        self.ui_changed = false;
        let phaser_put = match &cmd {
            // Editing a phaser preset (the editor's drags).
            Command::Edit {
                edit: pult_core::edit::Edit::PutPreset { preset },
            } if preset.phaser().is_some() => Some((0, preset.id)),
            // Editing a shape (the shape editor's drags).
            Command::Edit {
                edit: pult_core::edit::Edit::PutShape { shape },
            } => Some((1, shape.id)),
            _ => None,
        };
        let now = Instant::now();
        let coalesce = matches!((phaser_put, self.last_phaser_put),
            (Some(id), Some((last, at))) if id == last && now.duration_since(at) < COALESCE);
        let loads = matches!(cmd, Command::LoadShow { .. } | Command::NewShow { .. });
        // Programmer time: what the programmer showed before this command.
        let called = match &cmd {
            Command::ApplyPreset { preset } => self.show.resolve_preset(preset),
            _ => None,
        }
        .filter(|p| p.matricks.is_some())
        .map(|p| p.id);
        // A fade still running ends where the command sets a new value.
        let fading = self.state.programmer_fade > 0.0
            || called.is_some()
            || !self.state.transitions.is_empty();
        let mut before = fading.then(|| self.state.programmer_on_stage(&self.show));
        // Phasers that stop with this command may fade out or finish their cycle.
        let t0 = self.now();
        let mut phasers = self.state.running_phasers(&self.show, t0);
        let result = self.apply_inner(cmd);
        for r in self.moves.iter().filter_map(Follow::renumber) {
            phasers.retain_mut(|(_, l, _, _)| r.line(l));
            if let Some(b) = &mut before {
                r.keys(b, |k| &mut k.0);
            }
        }
        if !loads {
            self.state.end_phasers(&self.show, phasers, t0);
        }
        if let (Some(before), Some(frame)) = (&before, &self.last_frame) {
            let t = self.now();
            let current = frame.fixtures.clone();
            self.state
                .start_programmer_fade(&self.show, before, &current, t, called);
        }
        if loads {
            return result;
        }
        if self.show_rev != rev && !self.ui_changed {
            self.state.follow_cues(backup, &self.show);
            self.last_phaser_put = phaser_put.map(|id| (id, now));
            if coalesce && !self.history.is_empty() {
                self.prune_state();
                return result;
            }
            let layouts = self.show.ui.get("layouts");
            self.history.push(Step {
                show: backup.clone(),
                moves: self.moves.clone(),
                layouts: layouts
                    .filter(|l| backup.ui.get("layouts") != Some(l))
                    .cloned(),
            });
            if self.history.len() > HISTORY {
                self.history.remove(0);
            }
            self.prune_state();
        }
        result
    }

    /// Drops runtime references to things the show no longer has.
    fn prune_state(&mut self) {
        let show = &self.show;
        self.state.refresh_selection(show);
        let p = &mut self.state.programmer;
        p.values.retain(|id, _| show.unit(*id).is_some());
        p.inactive_values.retain(|id, _| show.unit(*id).is_some());
        let line_ok = |l: &pult_core::CueLine| {
            let target = match &l.target {
                pult_core::Target::Group(g) => show.group(*g).is_some(),
                pult_core::Target::Fixtures(_) => true,
            };
            let content = match &l.content {
                pult_core::LineContent::Preset(id) => show.preset(*id).is_some(),
                pult_core::LineContent::Phaser(p) => !p.legacy_ref,
                pult_core::LineContent::Values(_) | pult_core::LineContent::Release(_) => true,
            };
            target && content
        };
        p.lines.retain(line_ok);
        p.inactive_lines.retain(line_ok);
        self.state
            .playbacks
            .retain(|id, pb| show.sequence(*id).is_some_and(|s| pb.cue < s.cues.len()));
        self.state
            .faders
            .retain(|id, _| show.executor(*id).is_some());
    }

    fn apply_inner(&mut self, cmd: Command) -> Result<Value, String> {
        let now = self.now();
        self.state.last_now = now;
        let show = &self.show;
        let st = &mut self.state;
        let e = |e: pult_core::StateError| e.to_string();
        match cmd {
            // ---- show ----------------------------------------------------
            Command::GetShow => return Ok(json!(self.show)),
            Command::PutShow { mut show } => {
                show.sanitize();
                let errs = show.validate();
                if !errs.is_empty() {
                    return Err(errs.join("; "));
                }
                self.show = *show;
                self.show_changed();
            }
            Command::SaveShow { name } => {
                let info = match name {
                    None => self.store.save(&self.show).map_err(|e| e.to_string())?,
                    Some(name) => {
                        let name = self.free_show_name(&name)?;
                        let old = std::mem::replace(&mut self.show.name, name.clone());
                        let info = self.store.save(&self.show).map_err(|e| {
                            self.show.name = old;
                            e.to_string()
                        })?;
                        // No undo step, and Oops must not bring the old name back.
                        for step in &mut self.history {
                            step.show.name.clone_from(&name);
                        }
                        self.ui_changed = true;
                        self.show_rev += 1;
                        info
                    }
                };
                self.version = Some(info.version);
                self.dirty = false;
                return Ok(version_json(&info));
            }
            Command::ListVersions { name } => {
                let name = name.unwrap_or_else(|| self.show.name.clone());
                let v = self.store.versions(&name).map_err(|e| e.to_string())?;
                return Ok(json!(v.iter().map(version_json).collect::<Vec<_>>()));
            }
            Command::LoadShow { name, version } => {
                let name = name.unwrap_or_else(|| self.show.name.clone());
                let (show, info) = self.store.load(&name, version).map_err(|e| e.to_string())?;
                self.show = show;
                self.fill_looks();
                self.state = EngineState::default();
                // Oops must not bring back a show that is no longer loaded.
                self.history.clear();
                self.version = Some(info.version);
                self.dirty = false;
                self.show_rev += 1;
                return Ok(version_json(&info));
            }

            // ---- programmer ----------------------------------------------
            Command::Select { fixtures, mode } => st.select_fixtures(show, fixtures, mode),
            Command::SelectGroup { group, mode } => {
                st.select_group_mode(show, group, mode).map_err(e)?
            }
            Command::SelectNext => st.select_next().map_err(e)?,
            Command::SelectPrev => st.select_prev().map_err(e)?,
            Command::SelectAll => st.select_all_steps(),
            Command::FanAttribute {
                attribute,
                from,
                to,
            } => st.fan_attribute(show, attribute, from, to).map_err(e)?,
            Command::SetColor {
                hsb,
                to,
                quality,
                wheels,
                slot,
            } => st
                .set_color(
                    show,
                    hsb,
                    to,
                    quality,
                    wheels,
                    slot.map(|s| (s.attribute, s.value)),
                )
                .map_err(e)?,
            Command::SetMatricks { matricks } => st.set_matricks(show, matricks),
            Command::SetGrid { cells } => st.set_grid(show, cells),
            Command::SetGridCursor { x, y, z, to, mode } => {
                let c = st.programmer.cursor;
                let at = pult_core::model::GridPos::new(
                    x.unwrap_or(c.x),
                    y.unwrap_or(c.y),
                    z.unwrap_or(c.z),
                );
                let moves = x.is_some() || y.is_some() || z.is_some() || to.is_some();
                st.set_grid_cursor(moves.then_some((at, to)), mode)
            }
            Command::SelectDown => st.select_down(show).map_err(e)?,
            Command::SelectUp => st.select_up(show).map_err(e)?,
            Command::SelectStep { step } => st.select_step(step).map_err(e)?,
            Command::SetAttribute { attribute, value } => {
                st.set_attribute(show, attribute, value).map_err(e)?
            }
            Command::SetChannelSet { attribute, name } => {
                st.set_channel_set(show, attribute, &name).map_err(e)?
            }
            Command::NudgeAttribute {
                attribute,
                delta,
                linked,
            } => {
                // Delta 0 only activates the value.
                if delta != 0.0 {
                    st.align_turn(&attribute, &linked);
                }
                // What the fixtures have before Highlight, masters and
                // programmer fades (MA3: the Grand Master at half does not
                // make a cue's 80 % turn from 40 %); the blind state in Blind.
                let blind = st.blind || st.preview.is_some();
                let current = {
                    self.render_cache.lock().check(self.show_rev);
                    let mut cache = self.render_cache.lock();
                    if blind {
                        let b = st.blind_state(show);
                        pult_core::render::resolve_programming(show, &b, now, &mut cache)
                    } else {
                        pult_core::render::resolve_programming(show, st, now, &mut cache)
                    }
                };
                st.nudge_attribute(show, attribute, delta, &current)
                    .map_err(e)?
            }
            Command::ApplyPreset { preset } => {
                let id = show
                    .resolve_preset(&preset)
                    .map(|p| p.id)
                    .ok_or_else(|| format!("unknown preset {}", state::preset_label(&preset)))?;
                st.apply_preset_at(show, id, now).map_err(e)?
            }
            Command::PhaserStep { to } => st.move_step(show, to),
            Command::StepEdit { op } => st.edit_steps(show, op).map_err(e)?,
            Command::NudgeLayer {
                layer,
                attribute,
                delta,
                linked,
            } => {
                st.align_turn(&attribute, &linked);
                st.nudge_layer(show, layer, &attribute, delta).map_err(e)?
            }
            Command::SetLayer {
                layer,
                attribute,
                value,
            } => st.set_layer(show, layer, &attribute, value).map_err(e)?,
            Command::ProgrammerSync { on } => st.set_programmer_sync(on),
            Command::ProgrammerSingleStep { on } => st.programmer.single_step = on,
            Command::ProgrammerFeature { feature, pool } => {
                if feature.is_some() {
                    st.programmer.feature = feature;
                }
                if pool.is_some() {
                    st.programmer.preset_pool = pool;
                }
            }
            Command::RemoveValues { attributes } => st.remove_values(show, &attributes),
            Command::ApplyPresetStepped { preset } => {
                let id = show
                    .resolve_preset(&preset)
                    .map(|p| p.id)
                    .ok_or_else(|| format!("unknown preset {}", state::preset_label(&preset)))?;
                st.apply_preset_stepped(show, id, now).map_err(e)?
            }
            Command::Stomp {
                fixtures,
                attributes,
            } => {
                let n = st.stomp(show, fixtures, &attributes, now).map_err(e)?;
                return Ok(json!({ "count": n }));
            }
            Command::PhaserPhase { op, phaser } => {
                let n = st.phaser_phase(show, op, phaser).map_err(e)?;
                return Ok(json!({ "count": n }));
            }
            Command::ApplyPhaser { phaser } => {
                let id = st.apply_phaser(show, *phaser, now).map_err(e)?;
                return Ok(json!({ "id": id }));
            }
            Command::EditProgrammerPhaser { phaser } => {
                if !st.edit_programmer_phaser(*phaser) {
                    return Err("no such phaser in the programmer".into());
                }
                st.reshape(show);
            }
            Command::EditPresetPhaser { preset, phaser } => {
                let id = st
                    .edit_preset_phaser(show, preset, *phaser)
                    .ok_or("that preset does not run in the programmer")?;
                st.reshape(show);
                return Ok(json!({ "id": id }));
            }
            Command::NudgeTiming { delay, delta, fan } => {
                st.nudge_timing(delay, delta, fan).map_err(e)?
            }
            Command::ClearTiming { delay } => st.clear_timing(delay),
            Command::Clear => st.clear_programmer(),
            Command::ClearSelection => st.clear_selection(),
            Command::ClearActive => st.clear_active(),
            Command::Release { attributes } => st.release(show, attributes).map_err(e)?,
            Command::AtDefault { attributes } => st.at_default(show, attributes).map_err(e)?,
            Command::Invert => st.invert_selection(show),
            Command::ProgrammerTiming { delay, from, to } => {
                st.set_timing(delay, from, to).map_err(e)?
            }
            Command::TrackSheet { sequence } => {
                let s = show
                    .sequence(sequence)
                    .ok_or_else(|| format!("unknown sequence {sequence}"))?;
                return Ok(json!(pult_core::render::track_sheet(show, s)));
            }
            Command::ClearAll => st.clear_all(),
            Command::LoadCue { sequence, number } => {
                st.load_cue(show, sequence, number).map_err(e)?
            }
            Command::Blind { on } => st.blind = on,
            Command::Highlight { on } => st.highlight = on,
            Command::Freeze { on } => st.freeze = on,
            Command::Preview { sequence, cue } => {
                st.preview = match sequence {
                    None => None,
                    Some(seq) => {
                        let s = show
                            .sequence(seq)
                            .ok_or_else(|| format!("unknown sequence {seq}"))?;
                        let number = match cue {
                            Some(n) if s.cues.iter().any(|c| c.number == n) => n,
                            Some(n) => return Err(format!("no cue {n} in sequence {seq}")),
                            None => s
                                .cues
                                .first()
                                .map(|c| c.number)
                                .ok_or_else(|| format!("sequence {seq} has no cues"))?,
                        };
                        Some(state::PreviewCue {
                            sequence: seq,
                            cue: number,
                        })
                    }
                }
            }
            Command::ProgrammerFade { seconds } => {
                st.programmer_fade = if seconds.is_finite() {
                    seconds.clamp(0.0, 60.0)
                } else {
                    0.0
                }
            }
            Command::Update {
                sequence,
                cue,
                mode,
                cue_only,
            } => {
                let n =
                    state::update_cues(&mut self.show, &self.state, sequence, cue, mode, cue_only)
                        .map_err(e)?;
                self.show_changed();
                return Ok(json!({ "cues": n }));
            }
            Command::UpdatePreset { preset } => {
                let n = state::update_preset(&mut self.show, &self.state, &preset).map_err(e)?;
                self.show_changed();
                return Ok(json!({ "values": n }));
            }
            Command::StoreCue {
                sequence,
                number,
                name,
                fade,
                mode,
                cue_only,
                filter,
                shield,
                skip_tracked,
                output,
            } => {
                let taking = matches!(mode, StoreMode::Remove | StoreMode::Release);
                let from = self.store_source(output && !taking);
                let number = state::store_cue_with(
                    &mut self.show,
                    from.as_ref().unwrap_or(&self.state),
                    sequence,
                    number,
                    name,
                    fade,
                    mode,
                    cue_only,
                    &filter,
                    shield,
                    skip_tracked,
                )
                .map_err(e)?;
                self.show_changed();
                return Ok(json!({ "cue": number }));
            }
            Command::StoreGroup { group, name } => {
                state::store_group(&mut self.show, &self.state, group, name).map_err(e)?;
                self.show_changed();
            }
            Command::GridStore => {
                let name = state::grid_store(&mut self.show, &self.state).map_err(e)?;
                self.show_changed();
                return Ok(json!({ "fixture_type": name }));
            }
            Command::StoreDefault { remove } => {
                if self.state.programmer.selection.is_empty() {
                    return Err("select fixtures first".into());
                }
                let edit = if remove {
                    pult_core::edit::Edit::RemoveDefault {
                        fixtures: self.state.programmer.active_selection(),
                        attributes: Vec::new(),
                    }
                } else {
                    let (values, presets) = self.state.default_values(&self.show);
                    if values.is_empty() {
                        return Err("no values in the programmer to store as default".into());
                    }
                    pult_core::edit::Edit::StoreDefault { values, presets }
                };
                return self.apply_inner(Command::Edit { edit });
            }
            Command::Edit { edit } => {
                let moved = follows(std::slice::from_ref(&edit));
                let mut r = pult_core::edit::apply_all(&mut self.show, vec![edit])
                    .map_err(|e| e.to_string())?;
                self.follow(moved);
                self.state.reshape(&self.show);
                self.show_changed();
                return Ok(r.remove(0));
            }
            Command::EditBatch { edits } => {
                let moved = follows(&edits);
                let r =
                    pult_core::edit::apply_all(&mut self.show, edits).map_err(|e| e.to_string())?;
                self.follow(moved);
                self.state.reshape(&self.show);
                self.show_changed();
                return Ok(json!(r));
            }
            Command::NewShow { name, keep } => {
                let name = self.free_show_name(&name)?;
                // MA3 writes the new show file straight away; like Load Show,
                // Oops cannot bring the old show back (save it first).
                let show = self.show.new_keeping(&name, &keep);
                let info = self.store.save(&show).map_err(|e| e.to_string())?;
                self.show = show;
                self.state = EngineState::default();
                self.history.clear();
                self.version = Some(info.version);
                self.dirty = false;
                self.show_rev += 1;
                self.render_cache.invalidate();
                return Ok(version_json(&info));
            }
            Command::Oops => unreachable!("handled in apply"),
            Command::ImportGdtf { file_base64 } => {
                use base64::Engine as _;
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(file_base64.trim())
                    .map_err(|e| format!("bad base64: {e}"))?;
                let ft = pult_gdtf::import(&bytes).map_err(|e| e.to_string())?;
                let summary = json!({
                    "fixture_type": ft.id,
                    "modes": ft.modes.iter().map(|m| json!({"name": m.name, "footprint": m.footprint})).collect::<Vec<_>>(),
                });
                pult_core::edit::apply_all(
                    &mut self.show,
                    vec![pult_core::edit::Edit::PutFixtureType { fixture_type: ft }],
                )
                .map_err(|e| e.to_string())?;
                self.show_changed();
                return Ok(summary);
            }
            Command::StorePreset {
                preset,
                name,
                kind,
                scope,
                mode,
                matricks,
                embedded,
                output,
            } => {
                let from = self.store_source(output && mode != Some(StoreMode::Remove));
                let id = state::store_preset_with(
                    &mut self.show,
                    from.as_ref().unwrap_or(&self.state),
                    &preset,
                    name,
                    kind,
                    scope,
                    mode,
                    state::PresetKeep { matricks, embedded },
                )
                .map_err(e)?;
                self.show_changed();
                let p = self.show.preset(id).expect("just stored");
                return Ok(json!({ "preset": id, "address": p.address() }));
            }
            Command::ListInterfaces => return Ok(json!(crate::output::interfaces())),
            Command::ListShows => {
                let shows = self.store.list_shows().map_err(|e| e.to_string())?;
                return Ok(json!(shows));
            }
            Command::ReadShow { name, version } => {
                let (bytes, info) = self.store.read(&name, version).map_err(|e| e.to_string())?;
                let file = String::from_utf8(bytes).map_err(|e| e.to_string())?;
                return Ok(json!({ "name": name, "version": info.version, "file": file }));
            }
            Command::ImportShow { file } => {
                let (show, info) = self
                    .store
                    .import(file.as_bytes())
                    .map_err(|e| format!("not a Pult show file: {e}"))?;
                return Ok(json!({
                    "name": show.name,
                    "slug": pult_core::showfile::slug(&show.name),
                    "version": info.version,
                }));
            }
            Command::ScanShow { file } => {
                let src = pult_core::psr::parse(file.as_bytes()).map_err(|e| e.to_string())?;
                return Ok(json!(pult_core::psr::scan(&self.show, &src)));
            }
            Command::SetRecook { ask } => {
                self.ask_recook = ask;
                if !ask {
                    self.recook();
                }
                return Ok(Value::Null);
            }
            Command::SetUi { key, value } => {
                if value.is_null() {
                    self.show.ui.remove(&key);
                } else {
                    self.show.ui.insert(key, value);
                }
                // A setting, not an edit: saved with the show, but no Oops.
                self.dirty = true;
                self.show_rev += 1;
                self.ui_changed = true;
            }

            // ---- controller input ----------------------------------------
            Command::Input { event } => {
                let evs = self.input.event(
                    &self.show,
                    &self.show.input.bindings,
                    &mut self.state,
                    &event,
                    now,
                );
                self.screen_events.extend(evs);
                self.apply_ring_moves();
            }
            Command::InputRing { mut ring } => {
                // Moved onto the buttons: the faders stay where it was last.
                if ring.faders.is_none() {
                    ring.faders = self.show.input.ring(&ring.device).faders;
                }
                let ring = ring.tidy(self.show.input.grid(), self.show.input.first());
                self.show.input.put_ring(ring);
                self.dirty = true;
                self.show_rev += 1;
            }
            Command::ButtonGrid { width, first, off } => {
                let w = width.clamp(1, 32);
                let input = &mut self.show.input;
                if let Some(off) = off {
                    input.rings_off = off;
                }
                input.button_grid = (w != pult_core::input::BUTTON_GRID).then_some(w);
                if let Some(f) = first {
                    input.ring_first = Some(f.max(1));
                }
                let f = input.first();
                // Rings keep their row and column where they fit.
                for r in input
                    .rings
                    .iter_mut()
                    .filter(|r| r.area == pult_core::input::RingArea::Buttons)
                {
                    r.cols = r.cols.min(w);
                    let i = (r.origin as i32 - f as i32).max(0);
                    r.origin =
                        pult_core::input::Ring::place(i / w as i32, i % w as i32, r.cols, w, f);
                }
                self.dirty = true;
                self.show_rev += 1;
            }
            Command::InputLearn { on } => self.input.learn(on),
            Command::InputEdit { lights } => self.input.set_edit(lights),
            Command::DisplayConfig { open } => self.display_config = open,
            Command::Lock {
                screens,
                controls,
                password,
            } => {
                let opening = (self.lock_screens && !screens) || (self.input.locked && !controls);
                if opening {
                    if let Some(h) = &self.station.lock_password {
                        let now = self.now();
                        if now < self.lock_wrong.1 {
                            return Err(format!(
                                "too many wrong passwords, try again in {:.0} s",
                                (self.lock_wrong.1 - now).ceil()
                            ));
                        }
                        if !password.as_deref().is_some_and(|p| h.matches(p)) {
                            self.lock_wrong.0 += 1;
                            if self.lock_wrong.0 >= 5 {
                                self.lock_wrong = (0, now + 30.0);
                            }
                            return Err("wrong password".into());
                        }
                        self.lock_wrong = (0, 0.0);
                    }
                }
                self.lock_screens = screens;
                self.input.locked = controls;
            }
            Command::LockPassword { password } => {
                if self.lock_screens || self.input.locked {
                    return Err("unlock first".into());
                }
                self.station.lock_password = password
                    .filter(|p| !p.is_empty())
                    .map(|p| crate::station::Hashed::new(&p));
                self.station
                    .save(self.store.root())
                    .map_err(|e| format!("could not save station.json: {e}"))?;
            }
            Command::InputGrab { executor } => self.input.set_grab(executor),
            Command::KeyLights {
                lights,
                typing,
                encoders,
            } => {
                if let Some(l) = lights {
                    self.input.key_lights = l;
                }
                if let Some(t) = typing {
                    self.input.typing = t;
                }
                if let Some(m) = encoders {
                    self.input.encoders_marked = m;
                }
            }
            Command::SetInput { input } => {
                self.input_error = None;
                self.show.input = input;
                self.show_changed();
            }
            Command::InputBind { binding } => {
                let b = &mut self.show.input.bindings;
                // One target per hardware control: binding it again moves it.
                // A pad can have a ring pad binding (pads mode on) and one
                // other binding (pads mode off).
                match b.iter_mut().find(|x| {
                    x.device == binding.device
                        && x.control == binding.control
                        && x.target.is_ring_pad() == binding.target.is_ring_pad()
                }) {
                    Some(x) => *x = binding,
                    None => b.push(binding),
                }
                self.input.learn(false);
                self.show_changed();
            }
            Command::InputSurface { surface, bindings } => {
                let b = &mut self.show.input.bindings;
                b.retain(|x| x.surface.as_deref() != Some(surface.as_str()));
                for mut n in bindings {
                    n.surface = Some(surface.clone());
                    // One target per hardware control (ring pads aside):
                    // the layout's binding wins over a hand-made one.
                    b.retain(|x| {
                        !(x.device == n.device
                            && x.control == n.control
                            && x.target.is_ring_pad() == n.target.is_ring_pad())
                    });
                    b.push(n);
                }
                // No learn(false) here: Menu > Surfaces learns several
                // controls in a row and writes the surface after each one.
                self.show_changed();
            }
            Command::InputUnbind {
                device,
                control,
                ring,
            } => {
                let b = &mut self.show.input.bindings;
                let n = b.len();
                b.retain(|x| {
                    !(x.device == device
                        && x.control == control
                        && ring.is_none_or(|r| x.target.is_ring_pad() == r))
                });
                if b.len() == n {
                    return Err("no such binding".into());
                }
                self.show_changed();
            }
            Command::InputResetDevice { device } => {
                let p = pult_core::input::profile_for(&device)
                    .ok_or_else(|| format!("{device} has no profile with a default layout"))?;
                let defaults = p.default_bindings(&device);
                if defaults.is_empty() {
                    return Err(format!("{} has no default layout", p.name));
                }
                let b = &mut self.show.input.bindings;
                b.retain(|x| x.device != device);
                b.extend(defaults);
                self.show_changed();
            }

            // ---- playback ------------------------------------------------
            Command::Go { sequence } => st.go(show, sequence, now).map_err(e)?,
            Command::Back { sequence } => st.back(show, sequence, now).map_err(e)?,
            Command::Goto { sequence, cue } => st.goto(show, sequence, cue, now).map_err(e)?,
            Command::Load { sequence, number } => {
                st.load(show, sequence, number, now).map_err(e)?
            }
            Command::Off { sequence } => st.off(show, sequence, now),
            Command::Pause { sequence } => st.pause(sequence, now),
            Command::Flash { sequence, on } => st.flash(show, sequence, on, now).map_err(e)?,
            Command::ExecutorGo { at } => {
                let s = exec_sequence(show, st, &at)?;
                st.go(show, s, now).map_err(e)?
            }
            Command::ExecutorBack { at } => {
                let s = exec_sequence(show, st, &at)?;
                st.back(show, s, now).map_err(e)?
            }
            Command::ExecutorOff { at } => {
                let s = exec_sequence(show, st, &at)?;
                st.off(show, s, now)
            }
            Command::ExecutorPause { at } => {
                let s = exec_sequence(show, st, &at)?;
                st.pause(s, now)
            }
            Command::ExecutorFlash { at, on } => {
                let s = exec_sequence(show, st, &at)?;
                st.flash(show, s, on, now).map_err(e)?
            }
            Command::ExecutorKey { at, key, pressed } => {
                let id = exec_id(show, st, &at)?;
                st.executor_key(show, id, key, pressed, now).map_err(e)?
            }
            Command::ExecutorFn { at, func, pressed } => {
                let id = exec_id(show, st, &at)?;
                st.key_function(show, id, func, pressed, now).map_err(e)?
            }
            Command::SequenceFn {
                sequence,
                func,
                pressed,
            } => st
                .sequence_function(show, sequence, func, pressed, now)
                .map_err(e)?,
            Command::Fader { at, value } => {
                let id = exec_id(show, st, &at)?;
                st.set_fader(show, id, value, now).map_err(e)?
            }
            Command::FaderRelease { at, double_tap } => {
                let id = exec_id(show, st, &at)?;
                st.release_fader(show, id, double_tap, now).map_err(e)?;
            }
            Command::ExecKnob { at, func, value } => {
                let id = exec_id(show, st, &at)?;
                match show.executor(id).map(|e| e.assignment.clone()) {
                    Some(pult_core::Assignment::Sequence(seq)) => {
                        st.set_knob(show, func, seq, value, now)
                    }
                    _ => return Err("the executor has no sequence".into()),
                }
            }
            Command::ExecTurn { at, steps } => {
                let id = exec_id(show, st, &at)?;
                let turned = st.executor_turn(show, id, steps, now).map_err(e)?;
                return Ok(json!({ "turned": turned }));
            }
            Command::Page { page } => st.set_page(page),
            Command::Learn { master, at } => {
                let m = speed_master(show, st, master, &at)?;
                st.tap(show, m, now);
                return Ok(json!({ "bpm": st.speed_bpm.get(&m) }));
            }
            Command::SpeedBpm { master, at, bpm } => {
                let m = speed_master(show, st, master, &at)?;
                st.set_bpm_source(m, pult_core::model::BpmSource::Manual);
                match bpm.filter(|b| b.is_finite() && *b > 0.0) {
                    Some(b) => st.speed_bpm.insert(m, b.clamp(1.0, 600.0)),
                    None => st.speed_bpm.remove(&m),
                };
                st.apply_rates(show, now);
            }
            Command::BpmSource { master, at, source } => {
                let m = speed_master(show, st, master, &at)?;
                st.set_bpm_source(m, source);
                if source == pult_core::model::BpmSource::Link && self.link.enabled {
                    st.follow_link(show, self.link.tempo.map(|t| t as f32), now);
                }
            }
            Command::SpeedLevel { master, value } => {
                let m = speed_master(show, st, Some(master), &ExecRef::default())?;
                st.set_speed_level(show, m, value, now);
            }
            Command::Speed1 {
                master: Some(m), ..
            }
            | Command::Rate1 {
                master: Some(m), ..
            } => {
                let m = speed_master(show, st, Some(m), &ExecRef::default())?;
                st.speed1(show, m, now);
            }
            Command::Speed1 { master: None, at } => {
                let id = exec_id(show, st, &at)?;
                st.executor_reset_speed(show, id, false, now).map_err(e)?;
            }
            Command::Rate1 { master: None, at } => {
                if at.executor.is_none() && at.slot.is_none() {
                    let ids: Vec<_> = show
                        .executors
                        .iter()
                        .filter(|x| x.assignment == Assignment::RateMaster)
                        .map(|x| x.id)
                        .collect();
                    if ids.is_empty() {
                        return Err("no rate master is assigned to an executor".into());
                    }
                    for id in ids {
                        st.set_fader(show, id, 0.5, now).map_err(e)?;
                    }
                } else {
                    let id = exec_id(show, st, &at)?;
                    st.executor_reset_speed(show, id, true, now).map_err(e)?;
                }
            }
            Command::GrandMaster { value } => st.set_grand_master(value),
            Command::Blackout { on } => st.blackout = on,
            Command::Output { on } => self.set_output(on),

            Command::GetState => return Ok(self.snapshot()),
            Command::Ping => {}
        }
        Ok(Value::Null)
    }

    /// Everything a UI needs to draw the current state.
    /// Pult listens to Ableton Link while a speed master follows it.
    pub fn link_enabled(&self) -> bool {
        self.state
            .bpm_source
            .values()
            .any(|s| *s == pult_core::model::BpmSource::Link)
    }

    /// Where linkscope is (show setting `ui.linkscope`, DJ decks window settings);
    /// empty = find it on the network.
    pub fn linkscope_address(&self) -> String {
        self.show
            .ui
            .get("linkscope")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    }

    /// The Link listener's news: speed masters on Link take the tempo.
    pub fn set_link(&mut self, status: crate::link::LinkStatus) {
        if status.enabled {
            let now = self.now();
            self.state
                .follow_link(&self.show, status.tempo.map(|t| t as f32), now);
        }
        self.link = status;
    }

    pub fn snapshot(&self) -> Value {
        let playbacks: Vec<Value> = self
            .state
            .playbacks
            .iter()
            .filter_map(|(id, pb)| {
                let seq = self.show.sequence(*id)?;
                let cue = seq.cues.get(pb.cue)?;
                // A loaded cue (MA3 Load) is the next cue.
                let next = self
                    .state
                    .loaded_cue(seq)
                    .filter(|&i| i != pb.cue)
                    .and_then(|i| seq.cues.get(i))
                    .or(seq.cues.get(pb.cue + 1))
                    .or(if seq.wrap { seq.cues.first() } else { None });
                Some(json!({
                    "sequence": id,
                    "cue_index": pb.cue,
                    "cue_number": cue.number,
                    "cue_name": cue.name,
                    "next_cue_number": next.map(|c| c.number),
                    "next_cue_name": next.map(|c| c.name.clone()),
                    "paused": pb.paused_at.is_some(),
                    "releasing": pb.release.is_some(),
                    "flash": pb.flash,
                    "rate": pb.rate,
                    "crossfade": pb.manual.map(|m| m.progress),
                    "from_cue_number": pb.from_cue.and_then(|i| seq.cues.get(i)).map(|c| c.number),
                    "priority": seq.priority,
                    "mib": seq.mib,
                }))
            })
            .collect();
        let dmx: serde_json::Map<String, Value> = self
            .last_frame
            .iter()
            .flat_map(|f| f.universes.iter())
            .map(|(u, buf)| (u.to_string(), json!(buf.to_vec())))
            .collect();
        // Every running phaser's clock: key -> [cycles now, cycles per
        // second], so previews (phaser editor) run in step with the output
        // instead of on the browser's own clock.
        let now = self.now();
        let clocks: serde_json::Map<String, Value> = self
            .state
            .phaser_rates(&self.show)
            .into_iter()
            .map(|(k, r)| {
                let c = self.state.phaser_cycles(&k, now, r.rate);
                (k, json!([c, r.rate]))
            })
            .collect();
        json!({
            "time": now,
            "clocks": clocks,
            "show": { "name": self.show.name, "version": self.version, "dirty": self.dirty, "rev": self.show_rev },
            "state": self.state,
            "playbacks": playbacks,
            // MAtricks result: active fixtures in order, their fan position
            // and how many Next/Prev steps the selection has.
            "selection": {
                "active": self.state.programmer.active_selection(),
                "fan": self.state.programmer.fan_positions(),
                "steps": self.state.programmer.step_count(),
                // MA3 step bar "n / m": programmer phaser steps of the selection.
                "phaser_steps": self.state.phaser_step_count(&self.show),
                // Selection-grid cell of each selected fixture, selection order.
                // The selection's values before Highlight, masters and
                // programmer fades: what its encoders show.
                "live": self.blind_programming.as_ref().or(self.last_frame.as_ref().map(|f| &f.programming)),
                "grid": self.state.programmer.selection.iter().zip(self.state.programmer.grid_cells()).map(|(f, (x, y, z))| json!([f, x, y, z])).collect::<Vec<_>>(),
                // MAtricks per selected fixture (selection order): [unit,
                // units, fan position, wing, group] for X, Y, Z, and the
                // layer values it gets (fade, delay, speed, phase).
                "places": self.state.programmer.places().iter().map(|p| p.iter().map(|a| json!([a.unit, a.units, a.t, a.wing, a.group])).collect::<Vec<_>>()).collect::<Vec<_>>(),
                "layers": self.state.programmer.layer_values(),
            },
            "fixtures": self.last_frame.as_ref().map(|f| &f.fixtures),
            "blind_fixtures": self.blind_fixtures,
            // The same as DMX, for the 3D window's Follow Preview. Never sent out.
            "blind_dmx": self.blind_fixtures.as_ref().map(|v| pult_core::render::encode(&self.show, v)
                .iter().map(|(u, buf)| (u.to_string(), json!(buf.to_vec()))).collect::<serde_json::Map<_, _>>()),
            // Cues kept out of date after an ingredient change (cooked cues).
            "stale_cues": self.stale_cues,
            "ask_recook": self.ask_recook,
            "dmx": dmx,
            "output": OutputView { stats: &self.stats, switch: &self.station.output },
            "link": self.link,
            // Devices that may not do everything (Menu > Devices).
            "limited": self.station.devices.iter().filter(|(_, d)| d.rights != Default::default())
                .map(|(k, d)| (k.clone(), json!(d.rights))).collect::<serde_json::Map<_, _>>(),
            "input": self.input_snapshot(),
            "display_config": self.display_config,
            "lock": { "screens": self.lock_screens, "controls": self.input.locked, "password": self.station.lock_password.is_some() },
            "input_owner": self.input_owner(),
            "input_keys": self.input_keys(),
        })
    }
}

impl Engine {
    /// The screen that acts on controller keys and encoders: the newest
    /// that claimed them and is still connected.
    pub fn input_owner(&self) -> Option<u64> {
        self.input_claims.last().copied()
    }

    /// The screen that gets command keys (Store, Clear, Please …), executor
    /// keys that complete a typed command and Select: the owner when it
    /// shows a command line, else a screen with one (one that wants input
    /// first, newest claim first; else the one connected first), else the
    /// owner. So routing the encoders to an encoder-only screen doesn't
    /// take Store and Clear away from the screen you type on.
    pub fn input_keys(&self) -> Option<u64> {
        let owner = self.input_owner();
        if owner.is_some_and(|o| self.cmdline_screens.contains(&o)) {
            return owner;
        }
        self.input_claims
            .iter()
            .rev()
            .find(|c| self.cmdline_screens.contains(c))
            .or(self.cmdline_screens.first())
            .copied()
            .or(owner)
    }

    /// A screen shows a command line (`on`) or not.
    pub fn set_cmdline(&mut self, client: u64, on: bool) {
        let has = self.cmdline_screens.contains(&client);
        if on && !has {
            self.cmdline_screens.push(client);
        } else if !on && has {
            self.cmdline_screens.retain(|&c| c != client);
        }
    }

    /// A screen wants controller keys and encoders (`on`) or lets them go.
    /// `take`: it becomes the owner (the operator asked on that screen);
    /// without, it only takes them when no other screen has them (a screen
    /// that connects or reloads never steals them).
    pub fn claim_input(&mut self, client: u64, on: bool, take: bool) {
        self.input_claims.retain(|&c| c != client);
        if on && (take || self.input_claims.is_empty()) {
            self.input_claims.push(client);
        } else if on {
            self.input_claims.insert(0, client);
        }
    }
}

/// Fixture renumberings in a list of edits, in order, so runtime state can
/// follow them.
impl Engine {
    /// Runtime state follows Move Group/Phaser/Sequence n At m.
    /// Runtime state (and the last frame, which Freeze holds) moves along
    /// with ids that changed in the show.
    fn follow(&mut self, moves: Vec<Follow>) {
        for m in &moves {
            match m {
                Follow::Pool(pool, from, to) => self.state.move_pool_item(*pool, *from, *to),
                Follow::Fixtures(map) => {
                    let r = Renumber::new(map);
                    self.state.renumber_fixtures(&r);
                    if let Some(f) = &mut self.last_frame {
                        r.keys(&mut f.fixtures, |k| k);
                        r.keys(&mut f.programming, |k| k);
                    }
                }
            }
        }
        self.moves.extend(moves);
    }
}

/// One Oops step.
pub struct Step {
    /// The show before it.
    show: Show,
    /// Its pool moves (Move Group 1 At 5) and renumberings, so runtime state
    /// can move back.
    moves: Vec<Follow>,
    /// The layouts after it, when it changed them (a fixture renumbering).
    layouts: Option<Value>,
}

/// Ids an edit changed, for the runtime state to follow; Oops goes [`Follow::back`].
#[derive(Debug, Clone)]
pub enum Follow {
    /// A pool object moved: pool, from, to.
    Pool(pult_core::edit::Pool, u32, u32),
    /// Fixtures got new ids: (from, to).
    Fixtures(Vec<(FixtureId, FixtureId)>),
}

impl Follow {
    fn back(&self) -> Follow {
        match self {
            Follow::Pool(pool, from, to) => Follow::Pool(*pool, *to, *from),
            Follow::Fixtures(map) => Follow::Fixtures(map.iter().map(|&(a, b)| (b, a)).collect()),
        }
    }

    fn renumber(&self) -> Option<Renumber> {
        match self {
            Follow::Fixtures(map) => Some(Renumber::new(map)),
            Follow::Pool(..) => None,
        }
    }
}

/// Id changes in a list of edits, in order.
fn follows(edits: &[pult_core::edit::Edit]) -> Vec<Follow> {
    use pult_core::edit::Edit;
    edits
        .iter()
        .filter_map(|e| match e {
            Edit::MovePoolItem { pool, from, to } => Some(Follow::Pool(*pool, *from, *to)),
            Edit::RenumberFixture { from, to } => Some(Follow::Fixtures(vec![(*from, *to)])),
            Edit::RenumberFixtures { map } => Some(Follow::Fixtures(map.clone())),
            _ => None,
        })
        .collect()
}

fn exec_id(show: &Show, st: &EngineState, at: &ExecRef) -> Result<ExecutorId, String> {
    match (at.executor, at.slot) {
        (Some(id), _) => show
            .executor(id)
            .map(|e| e.id)
            .ok_or_else(|| format!("unknown executor {id}")),
        (None, Some(slot)) => st
            .executor_at(show, at.page, slot)
            .map_err(|e| e.to_string()),
        (None, None) => Err("give `executor` or `slot`".into()),
    }
}

/// A speed master by number, or the one assigned to an executor.
fn speed_master(
    show: &Show,
    st: &EngineState,
    master: Option<SpeedMasterId>,
    at: &ExecRef,
) -> Result<SpeedMasterId, String> {
    if let Some(m) = master {
        return if (1..=SPEED_MASTERS).contains(&m) {
            Ok(m)
        } else {
            Err(format!(
                "speed master {m} does not exist (1-{SPEED_MASTERS})"
            ))
        };
    }
    let id = exec_id(show, st, at)?;
    match show.executor(id).map(|e| &e.assignment) {
        Some(Assignment::SpeedMaster(m)) => Ok(*m),
        _ => Err(format!("executor {id} is not a speed master")),
    }
}

fn exec_sequence(show: &Show, st: &EngineState, at: &ExecRef) -> Result<SequenceId, String> {
    let id = exec_id(show, st, at)?;
    EngineState::executor_sequence(show, id).map_err(|e| e.to_string())
}

fn version_json(v: &VersionInfo) -> Value {
    json!({ "version": v.version, "path": v.path, "saved": v.saved })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pult_core::sample::sample_show;
    use pult_core::Attribute;

    fn engine() -> Engine {
        let dir = std::env::temp_dir().join(format!(
            "pultd-test-{}-{:?}",
            std::process::id(),
            Instant::now()
        ));
        Engine::new(sample_show(), ShowStore::new(dir), None)
    }

    #[test]
    fn lock_password_guards_unlock() {
        let mut e = engine();
        e.apply(Command::LockPassword {
            password: Some("4711".into()),
        })
        .unwrap();
        e.apply(Command::Lock {
            screens: true,
            controls: true,
            password: None,
        })
        .unwrap();
        assert!(
            e.apply(Command::LockPassword { password: None }).is_err(),
            "no change while locked"
        );
        assert!(e
            .apply(Command::Lock {
                screens: false,
                controls: false,
                password: Some("1".into())
            })
            .is_err());
        assert!(e.lock_screens && e.input.locked);
        e.apply(Command::Lock {
            screens: false,
            controls: false,
            password: Some("4711".into()),
        })
        .unwrap();
        assert!(!e.lock_screens && !e.input.locked);
        // Kept in station.json, not in the show.
        let back = Engine::new(sample_show(), ShowStore::new(e.store.root()), None);
        assert!(back.station.lock_password.is_some());
        // Five wrong tries: a wait.
        e.apply(Command::Lock {
            screens: true,
            controls: false,
            password: None,
        })
        .unwrap();
        for _ in 0..5 {
            let _ = e.apply(Command::Lock {
                screens: false,
                controls: false,
                password: Some("0".into()),
            });
        }
        let err = e
            .apply(Command::Lock {
                screens: false,
                controls: false,
                password: Some("4711".into()),
            })
            .unwrap_err();
        assert!(err.contains("try again"), "{err}");
    }

    fn cmd(e: &mut Engine, json: &str) -> Result<Value, String> {
        let c: Command = serde_json::from_str(json).map_err(|e| e.to_string())?;
        e.apply(c)
    }

    #[test]
    fn one_screen_takes_controller_input() {
        // Two screens both want keys and encoders: only the newest acts, and
        // the other takes over when it lets go or disconnects.
        let mut e = engine();
        assert_eq!(e.snapshot()["input_owner"], Value::Null);
        e.claim_input(1, true, false);
        // A screen connecting later doesn't steal them.
        e.claim_input(2, true, false);
        assert_eq!(e.input_owner(), Some(1));
        // Asked for on screen 2: it takes them.
        e.claim_input(2, true, true);
        assert_eq!(e.input_owner(), Some(2));
        assert_eq!(e.snapshot()["input_owner"], 2);
        // Screen 2 lets go (or disconnects): back to screen 1.
        e.claim_input(2, false, false);
        assert_eq!(e.input_owner(), Some(1));
        e.claim_input(1, false, false);
        assert_eq!(e.input_owner(), None);
    }

    #[test]
    fn command_keys_go_to_a_screen_with_a_command_line() {
        let mut e = engine();
        // Screen 1 types commands, screen 2 is an encoder screen that took
        // the controller: encoders to 2, command keys stay on 1.
        e.set_cmdline(1, true);
        e.claim_input(2, true, true);
        assert_eq!(e.input_owner(), Some(2));
        assert_eq!(e.input_keys(), Some(1));
        assert_eq!(e.snapshot()["input_keys"], 1);
        // The owner has a command line too: it gets both.
        e.set_cmdline(2, true);
        assert_eq!(e.input_keys(), Some(2));
        // No screen with a command line: the owner.
        e.set_cmdline(1, false);
        e.set_cmdline(2, false);
        assert_eq!(e.input_keys(), Some(2));
        // Two other screens with one: the one that wants input wins.
        e.set_cmdline(3, true);
        e.set_cmdline(4, true);
        assert_eq!(e.input_keys(), Some(3));
        e.claim_input(4, true, false);
        assert_eq!(e.input_keys(), Some(4));
    }

    #[test]
    fn color_picker_sets_and_fans_the_selection() {
        use pult_core::{Attribute, FixtureId};
        let mut e = engine();
        let v = |e: &Engine, f: u32, a: Attribute| {
            e.state
                .programmer
                .values
                .get(&FixtureId::new(f))
                .and_then(|m| m.get(&a))
                .copied()
        };
        assert!(
            cmd(&mut e, r#"{"cmd":"set_color","hsb":[0,1,1]}"#).is_err(),
            "no selection"
        );
        cmd(&mut e, r#"{"cmd":"select","fixtures":[11,12,13,14,21]}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"set_color","hsb":[0,1,1]}"#).unwrap();
        assert_eq!(v(&e, 11, Attribute::ColorR), Some(1.0));
        assert_eq!(v(&e, 11, Attribute::ColorG), Some(0.0));
        assert_eq!(v(&e, 21, Attribute::ColorW), Some(0.0));
        // Quality 0 on pink: the white part goes to W on the RGBW wash.
        cmd(&mut e, r#"{"cmd":"set_color","hsb":[0,0.5,1],"quality":0}"#).unwrap();
        assert_eq!(v(&e, 21, Attribute::ColorW), Some(0.5));
        assert_eq!(v(&e, 21, Attribute::ColorR), Some(0.5));
        assert_eq!(
            v(&e, 11, Attribute::ColorG),
            Some(0.5),
            "RGB fixtures have no W"
        );
        // Align fan red to blue: first red, last blue, through green.
        cmd(
            &mut e,
            r#"{"cmd":"set_color","hsb":[0,1,1],"to":[240,1,1]}"#,
        )
        .unwrap();
        assert_eq!(v(&e, 11, Attribute::ColorR), Some(1.0));
        assert_eq!(v(&e, 21, Attribute::ColorB), Some(1.0));
        assert_eq!(
            v(&e, 13, Attribute::ColorG),
            Some(1.0),
            "hue 120 in the middle"
        );
        // Dimmers only: nothing to colour, no error.
        cmd(&mut e, r#"{"cmd":"select","fixtures":[1]}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"set_color","hsb":[0,1,1]}"#).unwrap();
    }

    #[test]
    fn load_sets_where_flash_and_go_start() {
        let mut e = engine();
        let current = |e: &Engine| {
            let pb = &e.state.playbacks[&1];
            e.show.sequence(1).unwrap().cues[pb.cue].number
        };
        // Load on an off sequence: nothing starts.
        cmd(&mut e, r#"{"cmd":"load","sequence":1,"number":3}"#).unwrap();
        assert!(e.state.playbacks.get(&1).is_none());
        // A flash starts at the loaded cue and uses the load up (MA3).
        cmd(&mut e, r#"{"cmd":"flash","sequence":1,"on":true}"#).unwrap();
        assert_eq!(current(&e), 3.0);
        assert!(e.state.loaded.is_empty());
        // Load while the flash holds: plays it at once, nothing stays loaded.
        cmd(&mut e, r#"{"cmd":"load","sequence":1,"number":2}"#).unwrap();
        assert_eq!(current(&e), 2.0);
        assert!(e.state.loaded.is_empty());
        cmd(&mut e, r#"{"cmd":"flash","sequence":1,"on":false}"#).unwrap();
        assert!(e.state.playbacks.get(&1).is_none());
        cmd(&mut e, r#"{"cmd":"flash","sequence":1,"on":true}"#).unwrap();
        assert_eq!(current(&e), 1.0, "Restart Mode First: back to cue 1");
        cmd(&mut e, r#"{"cmd":"flash","sequence":1,"on":false}"#).unwrap();
        // Restart Mode Current: the next bump replays the last loaded cue.
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"update_sequence","id":1,"restart":"current"}"#,
        )
        .unwrap();
        cmd(&mut e, r#"{"cmd":"flash","sequence":1,"on":true}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"load","sequence":1,"number":3}"#).unwrap();
        assert_eq!(current(&e), 3.0);
        cmd(&mut e, r#"{"cmd":"flash","sequence":1,"on":false}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"flash","sequence":1,"on":true}"#).unwrap();
        assert_eq!(current(&e), 3.0, "Current replays the last loaded cue");
        cmd(&mut e, r#"{"cmd":"flash","sequence":1,"on":false}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"update_sequence","id":1,"restart":"first"}"#,
        )
        .unwrap();
        // A Go from off starts at a loaded cue and uses the load up.
        cmd(&mut e, r#"{"cmd":"load","sequence":1,"number":2}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"go","sequence":1}"#).unwrap();
        assert_eq!(current(&e), 2.0);
        assert!(e.state.loaded.is_empty());
        // Load on a running (not held) sequence: the next Go goes there.
        cmd(&mut e, r#"{"cmd":"load","sequence":1,"number":1}"#).unwrap();
        assert_eq!(current(&e), 2.0);
        cmd(&mut e, r#"{"cmd":"go","sequence":1}"#).unwrap();
        assert_eq!(current(&e), 1.0);
        assert!(cmd(&mut e, r#"{"cmd":"load","sequence":1,"number":9}"#).is_err());
    }

    #[test]
    fn restart_mode_picks_the_cue_after_off() {
        let mut e = engine();
        let current = |e: &Engine| {
            let pb = &e.state.playbacks[&1];
            e.show.sequence(1).unwrap().cues[pb.cue].number
        };
        let restart = |e: &mut Engine, m: &str| {
            cmd(
                e,
                &format!(r#"{{"cmd":"edit","op":"update_sequence","id":1,"restart":"{m}"}}"#),
            )
            .unwrap();
        };
        cmd(&mut e, r#"{"cmd":"goto","sequence":1,"cue":1}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"off","sequence":1}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"go","sequence":1}"#).unwrap();
        assert_eq!(current(&e), 1.0, "First (default)");
        cmd(&mut e, r#"{"cmd":"goto","sequence":1,"cue":1}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"off","sequence":1}"#).unwrap();
        restart(&mut e, "current");
        cmd(&mut e, r#"{"cmd":"flash","sequence":1,"on":true}"#).unwrap();
        assert_eq!(current(&e), 2.0, "Current");
        cmd(&mut e, r#"{"cmd":"flash","sequence":1,"on":false}"#).unwrap();
        restart(&mut e, "next");
        cmd(&mut e, r#"{"cmd":"go","sequence":1}"#).unwrap();
        assert_eq!(current(&e), 3.0, "Next");
        // A loaded cue wins over the Restart Mode.
        cmd(&mut e, r#"{"cmd":"off","sequence":1}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"load","sequence":1,"number":1}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"go","sequence":1}"#).unwrap();
        assert_eq!(current(&e), 1.0);
    }

    #[test]
    fn running_cue_follows_show_edits() {
        let mut e = engine();
        let current = |e: &Engine| {
            let pb = &e.state.playbacks[&1];
            e.show.sequence(1).unwrap().cues[pb.cue].number
        };
        cmd(&mut e, r#"{"cmd":"goto","sequence":1,"cue":2}"#).unwrap();
        assert_eq!(current(&e), 3.0);
        cmd(&mut e, r#"{"cmd":"select","fixtures":[1]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Dimmer","value":0.3}"#,
        )
        .unwrap();
        cmd(&mut e, r#"{"cmd":"store_cue","sequence":1,"number":1.5}"#).unwrap();
        assert_eq!(
            current(&e),
            3.0,
            "storing an earlier cue must not move the playback"
        );
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"delete_cue","sequence":1,"number":1}"#,
        )
        .unwrap();
        assert_eq!(
            current(&e),
            3.0,
            "deleting an earlier cue must not move the playback"
        );
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert_eq!(current(&e), 3.0);
        cmd(&mut e, r#"{"cmd":"edit_batch","edits":[{"op":"renumber_cue","sequence":1,"number":3,"to":0.5}]}"#).unwrap();
        assert_eq!(
            current(&e),
            0.5,
            "a renumbered running cue is still the running cue"
        );
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"delete_cue","sequence":1,"number":0.5}"#,
        )
        .unwrap();
        assert!(
            !e.state.playbacks.contains_key(&1),
            "deleting the running cue turns it off"
        );
    }

    #[test]
    fn move_all_cues_up_one_is_one_oops_step() {
        let mut e = engine();
        let nums = |e: &Engine| {
            e.show.sequences[0]
                .cues
                .iter()
                .map(|c| c.number)
                .collect::<Vec<_>>()
        };
        let before = nums(&e);
        assert!(before.len() > 1);
        let edits: Vec<String> = before
            .iter()
            .rev()
            .map(|n| {
                format!(
                    r#"{{"op":"renumber_cue","sequence":{},"number":{n},"to":{}}}"#,
                    e.show.sequences[0].id,
                    n + 1.0
                )
            })
            .collect();
        cmd(
            &mut e,
            &format!(r#"{{"cmd":"edit_batch","edits":[{}]}}"#, edits.join(",")),
        )
        .unwrap();
        assert_eq!(nums(&e), before.iter().map(|n| n + 1.0).collect::<Vec<_>>());
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert_eq!(nums(&e), before);
    }

    #[test]
    fn copy_cues_to_another_sequence_is_one_oops_step() {
        let mut e = engine();
        let src = e.show.sequences[0].clone();
        let mut dest = src.clone();
        dest.id = src.id + 1000;
        dest.cues.truncate(1);
        e.show.sequences.push(dest.clone());
        let first = src.cues[0].number;
        let mut edits: Vec<String> = src.cues[1..]
            .iter()
            .map(|c| {
                format!(
                    r#"{{"op":"copy_cue","sequence":{},"number":{},"to":{},"to_sequence":{}}}"#,
                    src.id, c.number, c.number, dest.id
                )
            })
            .collect();
        edits.push(format!(
            r#"{{"op":"copy_cue","sequence":{},"number":{first},"to":{first},"to_sequence":{},"mode":"overwrite"}}"#,
            src.id, dest.id
        ));
        cmd(
            &mut e,
            &format!(r#"{{"cmd":"edit_batch","edits":[{}]}}"#, edits.join(",")),
        )
        .unwrap();
        let d = e.show.sequence(dest.id).unwrap();
        assert_eq!(d.cues.len(), src.cues.len());
        assert_eq!(d.cues[0].lines, src.cues[0].lines);
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert_eq!(e.show.sequence(dest.id).unwrap().cues.len(), 1);
    }

    #[test]
    fn profile_default_layout_only_when_unmapped() {
        let mut e = engine();
        e.device_connected("Traktor Kontrol F1");
        let n = e.show.input.bindings.len();
        assert!(n > 20);
        // Plugged in again: the show's own (edited) mapping stays.
        e.show
            .input
            .rings
            .push(pult_core::input::Ring::new("Traktor Kontrol F1", 101));
        e.show.input.bindings.truncate(1);
        e.device_connected("Traktor Kontrol F1");
        assert_eq!(e.show.input.bindings.len(), 1);
        // No profile layout: nothing.
        e.device_connected("nanoKONTROL2");
        assert_eq!(e.show.input.bindings.len(), 1);
        // Reset to profile: the device's own bindings go, the layout comes back.
        cmd(
            &mut e,
            r#"{"cmd":"input_reset_device","device":"Traktor Kontrol F1"}"#,
        )
        .unwrap();
        assert_eq!(e.show.input.bindings.len(), n);
        assert!(cmd(
            &mut e,
            r#"{"cmd":"input_reset_device","device":"nanoKONTROL2"}"#
        )
        .is_err());
    }

    #[test]
    fn load_show_clears_oops() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"save_show"}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"rename_show","name":"Other"}"#,
        )
        .unwrap();
        cmd(&mut e, r#"{"cmd":"load_show","name":"Sample"}"#).unwrap();
        assert!(cmd(&mut e, r#"{"cmd":"oops"}"#).is_err());
    }

    #[test]
    fn encoders_turn_from_the_value_under_highlight_and_masters() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"select","fixtures":[1]}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"highlight","on":true}"#).unwrap();
        e.last_frame = Some(e.frame());
        cmd(
            &mut e,
            r#"{"cmd":"nudge_attribute","attribute":"Dimmer","delta":0.1}"#,
        )
        .unwrap();
        let v = e.state.programmer.values[&pult_core::fid(1)][&Attribute::Dimmer];
        assert!((v - 0.1).abs() < 1e-6, "turned from highlight's 100 %: {v}");
        cmd(&mut e, r#"{"cmd":"highlight","on":false}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"grand_master","value":0.5}"#).unwrap();
        e.last_frame = Some(e.frame());
        let s = e.snapshot();
        assert!((s["selection"]["live"]["1"]["Dimmer"].as_f64().unwrap() - 0.1).abs() < 1e-6);
    }

    /// MA3: Align works until another attribute is adjusted.
    #[test]
    fn align_switches_off_on_another_attribute() {
        let mut e = engine();
        let movers: Vec<_> = e
            .show
            .fixtures
            .iter()
            .map(|f| f.id)
            .filter(|f| e.show.unit(*f).is_some_and(|u| u.has(&Attribute::Pan)))
            .collect();
        cmd(
            &mut e,
            &json!({"cmd": "select", "fixtures": movers}).to_string(),
        )
        .unwrap();
        let on = r#"{"cmd":"set_matricks","matricks":{"align":"rise","align_transition":"slow"}}"#;
        let turn = |e: &mut Engine, a: &str, d: f32, linked: &str| {
            let c = json!({"cmd": "nudge_attribute", "attribute": a, "delta": d,
                "linked": linked.split_whitespace().collect::<Vec<_>>()});
            cmd(e, &c.to_string()).unwrap();
            e.state.programmer.matricks.align
        };
        use pult_core::Align;
        cmd(&mut e, on).unwrap();
        assert_eq!(turn(&mut e, "Dimmer", 0.1, ""), Align::Rise);
        assert_eq!(turn(&mut e, "Dimmer", 0.1, ""), Align::Rise);
        assert_eq!(turn(&mut e, "Pan", 0.0, ""), Align::Rise, "only activated");
        assert_eq!(turn(&mut e, "Pan", 0.1, ""), Align::Off);
        // The transition is kept for the next time.
        assert_eq!(
            e.state.programmer.matricks.align_transition,
            pult_core::AlignTransition::Slow
        );
        // That turn already moved every fixture alike.
        let pans: Vec<f32> = e
            .state
            .programmer
            .values
            .values()
            .filter_map(|v| v.get(&Attribute::Pan).copied())
            .collect();
        assert!(
            pans.len() > 1 && pans.iter().all(|p| *p == pans[0]),
            "{pans:?}"
        );
        // Switched on again it takes the next attribute; linked ones count as one.
        cmd(&mut e, on).unwrap();
        for a in ["Pan", "Tilt", "Pan", "Tilt"] {
            assert_eq!(turn(&mut e, a, 0.1, "Pan Tilt"), Align::Rise);
        }
        assert_eq!(turn(&mut e, "Dimmer", 0.1, ""), Align::Off);
    }

    #[test]
    fn store_from_output_takes_what_the_stage_shows() {
        let mut e = engine();
        // On stage by a cue, not in the programmer.
        cmd(&mut e, r#"{"cmd":"select","fixtures":[11,12]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Dimmer","value":0.7}"#,
        )
        .unwrap();
        cmd(&mut e, r#"{"cmd":"store_cue","sequence":77}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"clear_all"}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"go","sequence":77}"#).unwrap();
        e.last_frame = Some(e.frame());
        // Only the selected fixture.
        cmd(&mut e, r#"{"cmd":"select","fixtures":[11]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"store_preset","preset":"1.70","output":true}"#,
        )
        .unwrap();
        let held = |e: &Engine| {
            let p = e.show.presets.iter().find(|p| p.address() == "1.70");
            p.unwrap().content.steps[0].fixtures.clone()
        };
        let f = |n: u32| FixtureId::new(n);
        assert_eq!(held(&e).keys().copied().collect::<Vec<_>>(), [f(11)]);
        assert_eq!(held(&e)[&f(11)][&Attribute::Dimmer], 0.7);
        // Nothing selected: every fixture.
        cmd(&mut e, r#"{"cmd":"clear_all"}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"store_preset","preset":"1.70","mode":"merge","output":true}"#,
        )
        .unwrap();
        assert!(held(&e).len() > 2);
        // The programmer itself is left alone, a cue can be stored too.
        assert!(e.state.programmer.is_empty());
        cmd(&mut e, r#"{"cmd":"store_cue","sequence":78,"output":true}"#).unwrap();
        assert!(!e.show.sequence(78).unwrap().cues[0].lines.is_empty());
    }

    #[test]
    fn console_commands_round_trip() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"select_group","group":1}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"select","fixtures":[1],"mode":"add"}"#).unwrap();
        assert_eq!(e.state.programmer.selection.len(), 5);
        cmd(&mut e, r#"{"cmd":"select_next"}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"select_all"}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"apply_preset","preset":"4.3"}"#).unwrap();
        assert!(cmd(&mut e, r#"{"cmd":"apply_preset","preset":"4.99"}"#)
            .unwrap_err()
            .contains("4.99"));
        e.last_frame = Some(e.frame());
        cmd(
            &mut e,
            r#"{"cmd":"nudge_attribute","attribute":"Dimmer","delta":0.1}"#,
        )
        .unwrap();
        let r = cmd(
            &mut e,
            r#"{"cmd":"apply_phaser","phaser":{"steps":[{"Dimmer":1},{"Dimmer":0}],"bpm":60}}"#,
        )
        .unwrap();
        assert_eq!(r["id"], 1);
        cmd(
            &mut e,
            r#"{"cmd":"edit_programmer_phaser","phaser":{"id":1,"steps":[{"Dimmer":1},{"Dimmer":0}],"bpm":90}}"#,
        )
        .unwrap();
        let r = cmd(&mut e, r#"{"cmd":"store_preset","preset":"1.7"}"#).unwrap();
        assert_eq!(r["address"], "1.7");
        cmd(&mut e, r#"{"cmd":"clear_selection"}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"clear_active"}"#).unwrap();
        assert!(e.state.programmer.is_empty());
        cmd(&mut e, r#"{"cmd":"clear_all"}"#).unwrap();
        assert!(e.state.programmer.is_clear());

        cmd(
            &mut e,
            r#"{"cmd":"executor_key","slot":101,"key":0,"pressed":true}"#,
        )
        .unwrap();
        assert!(e.state.playbacks.contains_key(&1));
        cmd(&mut e, r#"{"cmd":"select","fixtures":[11]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"ColorG","value":0.5}"#,
        )
        .unwrap();
        assert_eq!(cmd(&mut e, r#"{"cmd":"update"}"#).unwrap()["cues"], 1);
        let r = cmd(&mut e, r#"{"cmd":"update_preset","preset":2}"#).unwrap();
        assert_eq!(r["values"], 1); // Red now has green 0.5 on fixture 11
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"executor_keys","page":1,"slot":101,"keys":["toggle","temp"]}"#,
        )
        .unwrap();
        assert_eq!(e.show.executors[0].keys.len(), 1);
    }

    #[test]
    fn programmer_modes_over_the_api() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"select","fixtures":[1]}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"blind","on":true}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Dimmer","value":1}"#,
        )
        .unwrap();
        let f = e.frame();
        assert_eq!(f.universes[&1][0], 0, "blind: stage untouched");
        assert_eq!(
            e.blind_fixtures.as_ref().unwrap()[&pult_core::fid(1)][&Attribute::Dimmer],
            1.0
        );
        e.last_frame = Some(f);
        assert!(e.snapshot()["blind_fixtures"].is_object());
        assert_ne!(e.snapshot()["blind_dmx"]["1"][0], 0, "the 3D's preview");
        assert_eq!(e.snapshot()["dmx"]["1"][0], 0);
        cmd(&mut e, r#"{"cmd":"preview","sequence":1,"cue":3}"#).unwrap();
        assert!(cmd(&mut e, r#"{"cmd":"preview","sequence":1,"cue":9}"#).is_err());
        cmd(&mut e, r#"{"cmd":"preview","sequence":null}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"blind","on":false}"#).unwrap();
        e.last_frame = Some(e.frame());
        assert!(e.blind_fixtures.is_none());
        assert!(e.snapshot()["blind_dmx"].is_null());
        assert_eq!(e.last_frame.as_ref().unwrap().universes[&1][0], 255);

        // Freeze holds the frame even when the programmer changes.
        cmd(&mut e, r#"{"cmd":"freeze","on":true}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Dimmer","value":0}"#,
        )
        .unwrap();
        assert_eq!(e.frame().universes[&1][0], 255);
        cmd(&mut e, r#"{"cmd":"freeze","on":false}"#).unwrap();
        assert_eq!(e.frame().universes[&1][0], 0);

        // Programmer time: a change starts a fade from the last frame.
        e.last_frame = Some(e.frame());
        cmd(&mut e, r#"{"cmd":"programmer_fade","seconds":5}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Dimmer","value":1}"#,
        )
        .unwrap();
        assert!(!e.state.transitions.is_empty());
        assert!(e.frame().universes[&1][0] < 255);

        // Edit Cue, then Store Remove / Cue only / Update Cue arrive.
        cmd(&mut e, r#"{"cmd":"load_cue","sequence":1,"number":2}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"store_cue","sequence":1,"number":2,"mode":"remove"}"#,
        )
        .unwrap();
        assert!(e.show.sequences[0].cues[1].lines.is_empty());
        cmd(
            &mut e,
            r#"{"cmd":"store_cue","sequence":1,"number":2,"mode":"merge","cue_only":true}"#,
        )
        .unwrap();
        // Same lines again: nothing left to update.
        assert!(cmd(&mut e, r#"{"cmd":"update","sequence":1,"cue":2}"#).is_err());
        cmd(&mut e, r#"{"cmd":"clear_all"}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"select","fixtures":[21]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"ColorR","value":0.3}"#,
        )
        .unwrap();
        let r = cmd(
            &mut e,
            r#"{"cmd":"store_preset","preset":"4.40","scope":"universal"}"#,
        )
        .unwrap();
        let p = e.show.preset(r["preset"].as_u64().unwrap() as u32).unwrap();
        assert_eq!(p.shared_values()[&Attribute::ColorR], 0.3);
        assert!(cmd(
            &mut e,
            r#"{"cmd":"store_preset","preset":"4.40","mode":"create"}"#
        )
        .is_err());
    }

    #[test]
    fn moving_a_group_or_sequence_keeps_selection_and_playback() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"select_group","group":1}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"go","sequence":1}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"edit_batch","edits":[{"op":"move_pool_item","pool":"group","from":1,"to":40},{"op":"move_pool_item","pool":"sequence","from":1,"to":41}]}"#).unwrap();
        assert!(e.state.playbacks.contains_key(&41) && !e.state.playbacks.contains_key(&1));
        assert!(e
            .state
            .programmer
            .sources
            .contains(&pult_core::state::SelectionSource::Group(40)));
        assert!(!e.state.programmer.selection.is_empty());
        // Oops moves them back.
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert!(e.state.playbacks.contains_key(&1));
        assert!(e
            .state
            .programmer
            .sources
            .contains(&pult_core::state::SelectionSource::Group(1)));
    }

    fn fx_line(id: u32, a: Attribute, v: f32) -> Vec<pult_core::CueLine> {
        vec![pult_core::CueLine {
            target: pult_core::Target::Fixtures(pult_core::fids([id])),
            content: pult_core::LineContent::Values([(a, v)].into()),
            ..Default::default()
        }]
    }

    /// Two tracking sequences of two empty Go cues each, no executors.
    fn two_sequences(fade: f32) -> Engine {
        let mut e = engine();
        e.show.executors.clear();
        e.show.sequences.truncate(2);
        for s in &mut e.show.sequences {
            s.tracking = true;
            s.cues.truncate(2);
            for c in &mut s.cues {
                c.fade = fade;
                c.trigger = pult_core::Trigger::Go;
                c.lines.clear();
            }
        }
        e
    }

    #[test]
    fn a_running_fade_follows_a_renumbering() {
        let mut e = two_sequences(10.0);
        e.show.sequences[0].cues[0].lines = fx_line(1, Attribute::Dimmer, 1.0);
        e.show.sequences[0].cues[1].lines = fx_line(1, Attribute::Dimmer, 0.0);
        e.show_changed();
        cmd(&mut e, r#"{"cmd":"go","sequence":1}"#).unwrap();
        e.state.playbacks.get_mut(&1).unwrap().started_at -= 100.0;
        cmd(&mut e, r#"{"cmd":"go","sequence":1}"#).unwrap();
        e.state.playbacks.get_mut(&1).unwrap().started_at -= 2.0;
        let dmx = |e: &mut Engine| e.frame().universes[&1][0];
        let before = dmx(&mut e);
        assert!((195..=205).contains(&before), "{before}");
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"renumber_fixture","from":1,"to":201}"#,
        )
        .unwrap();
        assert!(dmx(&mut e).abs_diff(before) <= 2, "{}", dmx(&mut e));
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert!(dmx(&mut e).abs_diff(before) <= 2, "{}", dmx(&mut e));
    }

    #[test]
    fn latest_sequence_keeps_a_renumbered_fixture() {
        let mut e = two_sequences(0.0);
        e.show.sequences[0].cues[0].lines = fx_line(31, Attribute::Pan, 0.1);
        e.show.sequences[0].cues[1].lines = fx_line(31, Attribute::Tilt, 0.6);
        e.show.sequences[1].cues[0].lines = fx_line(31, Attribute::Pan, 0.9);
        e.show_changed();
        // Sequence 1 only tracks its Pan the second time: sequence 2 has it.
        for s in [1, 2, 1] {
            cmd(&mut e, &format!(r#"{{"cmd":"go","sequence":{s}}}"#)).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let pan = |e: &mut Engine, id| e.frame().fixtures[&pult_core::fid(id)][&Attribute::Pan];
        assert_eq!(pan(&mut e, 31), 0.9);
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"renumber_fixture","from":31,"to":101}"#,
        )
        .unwrap();
        assert_eq!(pan(&mut e, 101), 0.9);
    }

    #[test]
    fn a_programmer_phaser_does_not_end_when_its_fixture_is_renumbered() {
        let mut e = engine();
        let id = e
            .show
            .presets
            .iter()
            .find(|p| p.phaser().is_some())
            .unwrap()
            .id;
        cmd(&mut e, r#"{"cmd":"select","fixtures":[31]}"#).unwrap();
        cmd(
            &mut e,
            &format!(r#"{{"cmd":"apply_preset","preset":{id}}}"#),
        )
        .unwrap();
        assert!(!e.state.running_phasers(&e.show, 0.0).is_empty());
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"renumber_fixture","from":31,"to":101}"#,
        )
        .unwrap();
        assert!(e.state.ending_phasers.is_empty());
        assert_eq!(e.state.running_phasers(&e.show, 0.0).len(), 1);
    }

    #[test]
    fn oops_of_a_renumbering_keeps_selection_and_values() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"select","fixtures":[1]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Dimmer","value":0.4}"#,
        )
        .unwrap();
        let before = e.frame().universes[&1];
        for map in ["[[1,201]]", "[[1,2],[2,1]]"] {
            cmd(
                &mut e,
                &format!(r#"{{"cmd":"edit","op":"renumber_fixtures","map":{map}}}"#),
            )
            .unwrap();
            assert!(e.frame().universes[&1] == before, "{map}");
            cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
            assert!(e.frame().universes[&1] == before, "Oops of {map}");
            assert_eq!(e.state.programmer.selection, pult_core::fids([1]));
        }
        // Fixture 2 deleted, 1 takes its number: nothing of the old 2 sticks.
        cmd(&mut e, r#"{"cmd":"select","fixtures":[2,1]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"edit_batch","edits":[{"op":"delete_fixtures","ids":[2]},{"op":"renumber_fixtures","map":[[1,2]]}]}"#,
        )
        .unwrap();
        assert_eq!(e.state.programmer.selection, pult_core::fids([2]));
        assert_eq!(
            e.state.programmer.values[&pult_core::fid(2)][&Attribute::Dimmer],
            0.4
        );
    }

    #[test]
    fn layouts_follow_a_renumbering_and_oops() {
        let mut e = engine();
        let layouts = json!([{"id": 1, "name": "Stage", "items": [
            {"fixture": 1, "x": 1, "y": 1},
            {"fixture": 2, "x": 2, "y": 1},
            {"fixture": "31.2", "x": 3, "y": 1},
            {"e": 1, "x": 4, "y": 1, "obj": {"kind": "group", "id": 1}},
        ]}]);
        cmd(
            &mut e,
            &json!({"cmd": "set_ui", "key": "layouts", "value": layouts}).to_string(),
        )
        .unwrap();
        let shown = |e: &Engine| -> Vec<Value> {
            e.show.ui["layouts"][0]["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i["fixture"].clone())
                .collect()
        };
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"renumber_fixtures","map":[[1,2],[2,1],[31,101]]}"#,
        )
        .unwrap();
        assert_eq!(shown(&e), [json!(2), json!(1), json!("101.2"), Value::Null]);
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert_eq!(e.show.ui["layouts"], layouts);
        // The number of a deleted fixture: its old element goes.
        cmd(
            &mut e,
            r#"{"cmd":"edit_batch","edits":[{"op":"delete_fixtures","ids":[2]},{"op":"renumber_fixtures","map":[[1,2]]}]}"#,
        )
        .unwrap();
        assert_eq!(shown(&e), [json!(2), json!("31.2"), Value::Null]);
    }

    #[test]
    fn oops_keeps_layouts_and_views_changed_since() {
        let mut e = engine();
        let ui = |e: &mut Engine, key: &str, value: Value| {
            let c = json!({"cmd": "set_ui", "key": key, "value": value});
            cmd(e, &c.to_string()).unwrap();
        };
        let label =
            r#"{"cmd":"edit","op":"put_group","group":{"id":1,"name":"New","fixtures":[1]}}"#;
        let name = e.show.group(1).unwrap().name.clone();
        ui(&mut e, "views", json!([1]));
        cmd(&mut e, label).unwrap();
        let later = json!([{"id": 1, "name": "Busk", "items": [{"fixture": 1, "x": 1, "y": 1}]}]);
        ui(&mut e, "layouts", later.clone());
        ui(&mut e, "views", Value::Null);
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert_eq!(e.show.group(1).unwrap().name, name);
        assert_eq!(e.show.ui["layouts"], later);
        assert!(!e.show.ui.contains_key("views"));

        // Work on a layout after a renumbering: it stays, on the old numbers.
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"renumber_fixtures","map":[[1,201]]}"#,
        )
        .unwrap();
        let moved = json!([{"id": 1, "name": "Busk", "items": [{"fixture": 201, "x": 5, "y": 1}]}]);
        ui(&mut e, "layouts", moved);
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert_eq!(
            e.show.ui["layouts"][0]["items"],
            json!([{"fixture": 1, "x": 5, "y": 1}])
        );
    }

    #[test]
    fn renumbering_fixtures_keeps_everything() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"select","fixtures":[31]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Pan","value":0.2}"#,
        )
        .unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"renumber_fixture","from":31,"to":101}"#,
        )
        .unwrap();
        assert!(e.show.fixture(101).is_some() && e.show.fixture(31).is_none());
        assert!(e
            .show
            .group(2)
            .unwrap()
            .fixtures
            .contains(&pult_core::fid(101)));
        assert_eq!(e.state.programmer.selection, pult_core::fids([101]));
        assert!(e.state.programmer.values.contains_key(&pult_core::fid(101)));
        // Swap two ids in one go; taken ids are refused.
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"renumber_fixtures","map":[[1,2],[2,1]]}"#,
        )
        .unwrap();
        assert!(cmd(
            &mut e,
            r#"{"cmd":"edit","op":"renumber_fixture","from":1,"to":11}"#
        )
        .unwrap_err()
        .contains("already used"));
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert!(e.show.fixture(101).is_some());
    }

    #[test]
    fn speed_master_learn_and_bpm() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"learn","executor":11}"#).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        let r = cmd(&mut e, r#"{"cmd":"learn","executor":11}"#).unwrap();
        assert!(r["bpm"].as_f64().unwrap() > 100.0);
        cmd(&mut e, r#"{"cmd":"speed_bpm","slot":109,"bpm":128}"#).unwrap();
        assert_eq!(e.state.speed_bpm[&1], 128.0);
        cmd(&mut e, r#"{"cmd":"speed_bpm","master":1,"bpm":90}"#).unwrap();
        assert_eq!(e.state.speed_bpm[&1], 90.0);
        cmd(&mut e, r#"{"cmd":"speed_level","master":3,"value":0.75}"#).unwrap();
        assert_eq!(e.state.speed_levels[&3], 0.75);
        assert!(cmd(&mut e, r#"{"cmd":"speed_bpm","master":17,"bpm":90}"#).is_err());
        cmd(&mut e, r#"{"cmd":"speed1","master":3}"#).unwrap();
        assert_eq!(
            (e.state.speed_levels[&3], e.state.speed_bpm[&3]),
            (0.5, 60.0)
        );
        cmd(&mut e, r#"{"cmd":"speed_bpm","slot":109,"bpm":140}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"speed1","slot":109}"#).unwrap();
        assert_eq!(e.state.speed_bpm[&1], 60.0);
        assert!(cmd(&mut e, r#"{"cmd":"speed1","master":17}"#).is_err());
        cmd(&mut e, r#"{"cmd":"rate1","master":3}"#).unwrap();
        e.state.speed_bpm.clear();
        cmd(&mut e, r#"{"cmd":"speed_bpm","slot":109,"bpm":null}"#).unwrap();
        assert!(e.state.speed_bpm.is_empty());
        cmd(&mut e, r#"{"cmd":"go","sequence":1}"#).unwrap();
        let snap = e.snapshot();
        assert_eq!(snap["playbacks"][0]["rate"], 1.0);
        assert_eq!(snap["playbacks"][0]["priority"], "normal");
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"update_sequence","id":1,"priority":"high","mib":true}"#,
        )
        .unwrap();
        assert!(e.show.sequence(1).unwrap().mib);
    }

    #[test]
    fn speed_master_follows_ableton_link() {
        use crate::link::LinkStatus;
        let mut e = engine();
        let link = |tempo: Option<f64>| LinkStatus {
            enabled: true,
            peers: tempo.is_some() as usize,
            tempo,
            error: None,
        };
        assert!(!e.link_enabled());
        cmd(&mut e, r#"{"cmd":"speed_bpm","master":1,"bpm":90}"#).unwrap();
        // Manual masters ignore Link.
        e.set_link(link(Some(127.5)));
        assert_eq!(e.state.speed_bpm[&1], 90.0);
        // On Link: takes the tempo at once, then follows it.
        cmd(&mut e, r#"{"cmd":"bpm_source","master":1,"source":"link"}"#).unwrap();
        assert!(e.link_enabled());
        assert_eq!(e.state.speed_bpm[&1], 127.5);
        e.set_link(link(Some(140.0)));
        assert_eq!(e.state.speed_bpm[&1], 140.0);
        assert_eq!(e.snapshot()["link"]["tempo"], 140.0);
        // Peers gone: keeps the last BPM.
        e.set_link(link(None));
        assert_eq!(e.state.speed_bpm[&1], 140.0);
        // Learn, a typed BPM or Speed1 go back to Manual.
        cmd(&mut e, r#"{"cmd":"speed_bpm","master":1,"bpm":100}"#).unwrap();
        assert_eq!(e.state.bpm_source(1), pult_core::model::BpmSource::Manual);
        e.set_link(link(Some(127.5)));
        assert_eq!(e.state.speed_bpm[&1], 100.0);
        cmd(&mut e, r#"{"cmd":"bpm_source","slot":109,"source":"link"}"#).unwrap();
        assert_eq!(e.state.bpm_source(1), pult_core::model::BpmSource::Link);
        cmd(&mut e, r#"{"cmd":"learn","master":1}"#).unwrap();
        assert_eq!(e.state.bpm_source(1), pult_core::model::BpmSource::Manual);
        cmd(&mut e, r#"{"cmd":"bpm_source","master":1,"source":"link"}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"speed1","master":1}"#).unwrap();
        assert_eq!(e.state.bpm_source(1), pult_core::model::BpmSource::Manual);
        assert!(cmd(
            &mut e,
            r#"{"cmd":"bpm_source","master":17,"source":"link"}"#
        )
        .is_err());
        // The Link key toggles it.
        cmd(&mut e, r#"{"cmd":"bpm_source","master":1,"source":"link"}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"executor_fn","executor":11,"func":"link","pressed":true}"#,
        )
        .unwrap();
        assert_eq!(e.state.bpm_source(1), pult_core::model::BpmSource::Manual);

        // Fader 50 %: the fader back to x1, BPM and Link kept.
        cmd(&mut e, r#"{"cmd":"bpm_source","master":1,"source":"link"}"#).unwrap();
        e.set_link(link(Some(128.0)));
        cmd(&mut e, r#"{"cmd":"speed_level","master":1,"value":0.8}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"executor_fn","executor":11,"func":"speed_x1","pressed":true}"#,
        )
        .unwrap();
        assert_eq!(e.state.speed_levels[&1], 0.5);
        assert_eq!(e.state.speed_bpm[&1], 128.0);
        assert_eq!(e.state.bpm_source(1), pult_core::model::BpmSource::Link);
    }

    /// Pool action of a Sequences pool: no executor needed.
    #[test]
    fn sequence_functions_without_an_executor() {
        let mut e = engine();
        let seq = e.show.sequences[0].id;
        e.show.executors.clear();
        let mut key = |func: &str, pressed: bool| {
            let c = format!(
                r#"{{"cmd":"sequence_fn","sequence":{seq},"func":"{func}","pressed":{pressed}}}"#
            );
            cmd(&mut e, &c).unwrap();
            e.state
                .playbacks
                .get(&seq)
                .is_some_and(|p| p.release.is_none())
        };
        assert!(key("flash", true));
        assert!(!key("flash", false));
        assert!(key("temp", true));
        assert!(!key("temp", false));
        assert!(key("toggle", true));
        assert!(key("toggle", false));
        assert!(!key("toggle", true));
    }

    #[test]
    fn ui_settings_and_show_list() {
        let mut e = engine();
        let undo_depth = e.history.len();
        cmd(
            &mut e,
            r#"{"cmd":"set_ui","key":"layout","value":{"grid":4}}"#,
        )
        .unwrap();
        assert_eq!(e.show.ui["layout"]["grid"], 4);
        assert!(e.dirty);
        assert_eq!(e.history.len(), undo_depth, "settings are not undo steps");
        cmd(&mut e, r#"{"cmd":"set_ui","key":"layout","value":null}"#).unwrap();
        assert!(!e.show.ui.contains_key("layout"));
        assert_eq!(cmd(&mut e, r#"{"cmd":"list_shows"}"#).unwrap(), json!([]));
        cmd(&mut e, r#"{"cmd":"save_show"}"#).unwrap();
        let shows = cmd(&mut e, r#"{"cmd":"list_shows"}"#).unwrap();
        assert_eq!(shows[0]["latest"], 1);
    }

    #[test]
    fn download_and_upload_show_files() {
        let mut e = engine();
        let run = |e: &mut Engine, v: Value| e.apply(serde_json::from_value(v).unwrap());
        cmd(&mut e, r#"{"cmd":"save_show"}"#).unwrap();
        let name = e.show.name.clone();
        let got = run(&mut e, json!({"cmd":"read_show","name":name})).unwrap();
        assert_eq!(got["version"], 1);
        let file = got["file"].as_str().unwrap().to_string();
        // Uploading it again adds version 2 of the same show, not loaded.
        let up = run(&mut e, json!({"cmd":"import_show","file":file})).unwrap();
        assert_eq!(up["version"], 2);
        assert_eq!(e.version, Some(1));
        // A renamed copy becomes a new show; an autosave wrapper works too.
        let mut v: Value = serde_json::from_str(&file).unwrap();
        v["name"] = json!("Other Show");
        let auto = json!({"state": {}, "show": v}).to_string();
        let up = run(&mut e, json!({"cmd":"import_show","file":auto})).unwrap();
        assert_eq!(up["name"], "Other Show");
        assert_eq!(up["version"], 1);
        let shows = cmd(&mut e, r#"{"cmd":"list_shows"}"#).unwrap();
        assert_eq!(shows.as_array().unwrap().len(), 2);
        // Junk is refused.
        assert!(run(&mut e, json!({"cmd":"import_show","file":"{}"})).is_err());
        assert!(run(&mut e, json!({"cmd":"import_show","file":"nope"})).is_err());
    }

    #[test]
    fn commands_drive_output() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"select","fixtures":[1]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Dimmer","value":1.0}"#,
        )
        .unwrap();
        assert_eq!(e.frame().universes[&1][0], 255);
        cmd(&mut e, r#"{"cmd":"grand_master","value":0.5}"#).unwrap();
        assert_eq!(e.frame().universes[&1][0], 128);
        cmd(&mut e, r#"{"cmd":"blackout","on":true}"#).unwrap();
        assert_eq!(e.frame().universes[&1][0], 0);
    }

    #[test]
    fn cached_cue_values_follow_show_edits() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"goto","sequence":1,"cue":0}"#).unwrap();
        e.state.playbacks.get_mut(&1).unwrap().started_at -= 100.0;
        let before = e.frame().fixtures.clone();
        // Overwrite cue 1 with fixture 1 at full: the running cue must show it.
        cmd(&mut e, r#"{"cmd":"select","fixtures":[1]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Dimmer","value":0.37}"#,
        )
        .unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"store_cue","sequence":1,"number":1,"mode":"overwrite"}"#,
        )
        .unwrap();
        cmd(&mut e, r#"{"cmd":"clear"}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"clear"}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"clear"}"#).unwrap();
        let after = e.frame().fixtures.clone();
        let dim = |f: &pult_core::FixtureValues| {
            f.get(&FixtureId::from(1))
                .and_then(|a| a.get(&Attribute::Dimmer))
                .copied()
        };
        assert_ne!(dim(&before), dim(&after));
        assert!(
            (dim(&after).unwrap() - 0.37).abs() < 0.01,
            "{:?}",
            dim(&after)
        );
    }

    #[test]
    fn autosave_restores_show_and_running_cues() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"goto","sequence":1,"cue":0}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"rename","pool":"group","id":1,"name":"Pars"}"#,
        )
        .unwrap();
        cmd(&mut e, r#"{"cmd":"grand_master","value":0.5}"#).unwrap();
        // Fade finished (a fade in progress restarts from the previous cue).
        e.state.playbacks.get_mut(&1).unwrap().started_at -= 100.0;
        let json = e.autosave_json().unwrap();
        assert!(e.autosave_json().is_none(), "nothing changed");
        e.store.write_autosave(&json).unwrap();
        let frame = e.frame();

        // "Restart": a fresh engine on the same store.
        let mut back = Engine::new(sample_show(), ShowStore::new(e.store.root()), None);
        let a = back.store.read_autosave().unwrap().unwrap();
        assert!(back.store.autosave_is_current(&a));
        back.restore(a);
        assert_eq!(back.show.group(1).unwrap().name, "Pars");
        assert!(back.dirty);
        assert_eq!(back.state.playbacks[&1].cue, 0);
        assert!(back.now() >= e.now() - 1.0);
        assert_eq!(back.frame().universes, frame.universes);
        // Programmer and grand master changes count as changes too.
        cmd(&mut back, r#"{"cmd":"grand_master","value":0.7}"#).unwrap();
        assert!(back.autosave_json().is_some());
    }

    #[test]
    fn autosave_keeps_per_attribute_ltp() {
        use pult_core::{fids, Cue, CueLine, LineContent, Sequence, Target};
        let line = |vals: &[(Attribute, f32)]| {
            CueLine::new(
                Target::Fixtures(fids([31])),
                LineContent::Values(vals.iter().cloned().collect()),
            )
        };
        let cue = |n: f64, l: CueLine| Cue {
            id: 0,
            number: n,
            lines: vec![l],
            ..Default::default()
        };
        let seq = |id: u32, tracking: bool, cues: Vec<Cue>| Sequence {
            id,
            name: format!("S{id}"),
            cues,
            tracking,
            ..e_seq()
        };
        fn e_seq() -> Sequence {
            sample_show().sequences[0].clone()
        }
        let mut show = sample_show();
        // A: cue 1 Pan 0, cue 2 changes only Dimmer (Pan tracks).
        show.sequences.push(seq(
            60,
            true,
            vec![
                cue(
                    1.0,
                    line(&[(Attribute::Pan, 0.0), (Attribute::Dimmer, 1.0)]),
                ),
                cue(2.0, line(&[(Attribute::Dimmer, 0.5)])),
            ],
        ));
        show.sequences.push(seq(
            61,
            false,
            vec![cue(1.0, line(&[(Attribute::Pan, 1.0)]))],
        ));
        let dir = std::env::temp_dir().join(format!("pultd-ltp-{}", std::process::id()));
        let mut e = Engine::new(show.clone(), ShowStore::new(&dir), None);
        cmd(&mut e, r#"{"cmd":"go","sequence":60}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"go","sequence":61}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"go","sequence":60}"#).unwrap();
        let pan = |e: &mut Engine| e.frame().fixtures[&FixtureId::from(31)][&Attribute::Pan];
        assert_eq!(pan(&mut e), 1.0, "tracked Pan is not sent again");
        let json = e.autosave_json().unwrap();
        e.store.write_autosave(&json).unwrap();
        let mut back = Engine::new(show, ShowStore::new(&dir), None);
        let a = back.store.read_autosave().unwrap().unwrap();
        back.restore(a);
        assert_eq!(pan(&mut back), 1.0, "a restore must not change the look");
    }

    #[test]
    fn a_crashing_command_is_undone() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"grand_master","value":0.5}"#).unwrap();
        let name = e.show.name.clone();
        e.crash = Some("apply");
        let err = cmd(&mut e, r#"{"cmd":"clear"}"#).unwrap_err();
        assert!(err.contains("internal error"), "{err}");
        assert_eq!(e.show.name, name);
        assert_eq!(e.state.grand_master, 0.5);
        // The engine keeps working.
        cmd(&mut e, r#"{"cmd":"grand_master","value":0.7}"#).unwrap();
        assert_eq!(e.state.grand_master, 0.7);
    }

    #[test]
    fn a_crashing_command_does_not_poison_the_lock() {
        let shared: Shared = Arc::new(Mutex::new(engine()));
        lock(&shared).crash = Some("apply");
        let s2 = shared.clone();
        std::thread::spawn(move || {
            let c: Command = serde_json::from_str(r#"{"cmd":"clear"}"#).unwrap();
            let _ = lock(&s2).apply(c);
        })
        .join()
        .unwrap();
        assert!(!shared.is_poisoned());
        // Even a poisoned lock is usable through `lock`.
        let s3 = shared.clone();
        let _ = std::thread::spawn(move || {
            let _g = s3.lock().unwrap();
            panic!("poison it");
        })
        .join();
        assert!(shared.is_poisoned());
        cmd(&mut lock(&shared), r#"{"cmd":"grand_master","value":0.3}"#).unwrap();
        assert!(!shared.is_poisoned());
    }

    #[test]
    fn a_crashing_render_holds_the_last_frame_and_recovers() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"select","fixtures":[1]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Dimmer","value":1.0}"#,
        )
        .unwrap();
        let good = e.frame();
        e.last_frame = Some(good.clone());
        assert_eq!(good.universes[&1][0], 255);
        e.crash = Some("frame");
        // First crash: last frame out, autosave restored (none here).
        assert_eq!(e.frame().universes, good.universes);
        assert!(e.stats.engine_error.is_some());
        assert!(!e.state.programmer.values.is_empty());
        // Second: runtime state dropped, still the last frame out.
        assert_eq!(e.frame().universes, good.universes);
        assert!(e.state.programmer.values.is_empty());
        assert_eq!(e.frame().universes, good.universes);
        // Fixed: renders again.
        e.crash = None;
        assert_eq!(e.frame().universes[&1][0], 0);
    }

    #[test]
    fn bad_numbers_are_refused_at_the_door() {
        use crate::api::check_numbers;
        let v = |s: &str| serde_json::from_str::<Value>(s).unwrap();
        assert!(
            check_numbers(&v(r#"{"cmd":"store_cue","sequence":1,"fade":-3}"#))
                .unwrap_err()
                .contains("fade cannot be negative")
        );
        assert!(check_numbers(&v(
            r#"{"cmd":"edit","op":"put_cue","sequence":1,"cue":{"trigger":{"wait":{"seconds":-1}}}}"#
        ))
        .is_err());
        assert!(check_numbers(&v(r#"{"cmd":"fader","value":1e300}"#)).is_err());
        assert!(check_numbers(&v(r#"{"cmd":"programmer_fade","seconds":1e9}"#)).is_err());
        assert!(check_numbers(&v(r#"{"cmd":"store_cue","sequence":1,"fade":2.5}"#)).is_ok());
        // Phaser phases and relative values may be negative.
        assert!(check_numbers(&v(r#"{"phase_from":-90,"values":{"Pan":-0.2}}"#)).is_ok());
    }

    #[test]
    fn errors_are_reported_not_panicked() {
        let mut e = engine();
        assert!(cmd(&mut e, r#"{"cmd":"go","sequence":99}"#)
            .unwrap_err()
            .contains("unknown sequence"));
        assert!(cmd(&mut e, r#"{"cmd":"executor_go","executor":9}"#).is_err());
        assert!(cmd(&mut e, r#"{"cmd":"executor_go"}"#)
            .unwrap_err()
            .contains("slot"));
        assert!(cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Dimmer","value":1}"#
        )
        .unwrap_err()
        .contains("nothing selected"));
    }

    #[test]
    fn save_then_load_versions() {
        let mut e = engine();
        let v1 = cmd(&mut e, r#"{"cmd":"save_show"}"#).unwrap();
        assert_eq!(v1["version"], 1);
        assert!(!e.dirty);
        cmd(&mut e, r#"{"cmd":"select_group","group":1}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"apply_preset","preset":3}"#).unwrap();
        let r = cmd(&mut e, r#"{"cmd":"store_cue","sequence":1,"name":"New"}"#).unwrap();
        assert_eq!(r["cue"], 4.0);
        assert!(e.dirty);
        cmd(&mut e, r#"{"cmd":"save_show"}"#).unwrap();
        let list = cmd(&mut e, r#"{"cmd":"list_versions"}"#).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 2);
        cmd(&mut e, r#"{"cmd":"load_show","version":1}"#).unwrap();
        assert_eq!(e.show.sequences[0].cues.len(), 3);
        assert_eq!(e.version, Some(1));
    }

    #[test]
    fn save_as_renames_and_keeps_playing() {
        let mut e = engine();
        let old = e.show.name.clone();
        cmd(&mut e, r#"{"cmd":"save_show"}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"executor_go","slot":101}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"select_group","group":1}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"apply_preset","preset":3}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"store_cue","sequence":1,"name":"New"}"#).unwrap();
        let depth = e.history.len();
        // A name that is taken is refused and changes nothing.
        let taken = json!({"cmd": "save_show", "name": old}).to_string();
        assert!(cmd(&mut e, &taken).unwrap_err().contains("already exists"));
        assert!(cmd(&mut e, r#"{"cmd":"save_show","name":"  "}"#).is_err());
        assert!(e.dirty);

        let r = cmd(&mut e, r#"{"cmd":"save_show","name":" Copy "}"#).unwrap();
        assert_eq!(r["version"], 1);
        assert_eq!(
            (e.show.name.as_str(), e.version, e.dirty),
            ("Copy", Some(1), false)
        );
        assert!(e.state.playbacks.contains_key(&1));
        assert_eq!(e.history.len(), depth);
        assert_eq!(e.store.versions(&old).unwrap().len(), 1);
        // Oops undoes the cue, not the name.
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert_eq!(e.show.sequences[0].cues.len(), 3);
        assert_eq!(e.show.name, "Copy");
    }

    #[test]
    fn executors_by_slot_follow_the_page() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"executor_go","slot":101}"#).unwrap();
        assert!(e.state.playbacks.contains_key(&1));
        cmd(&mut e, r#"{"cmd":"page","page":2}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"executor_flash","slot":101,"on":true}"#).unwrap();
        assert!(e.state.playbacks[&2].flash);
        cmd(&mut e, r#"{"cmd":"executor_flash","slot":101,"on":false}"#).unwrap();
        assert!(!e.state.playbacks.contains_key(&2));
        cmd(&mut e, r#"{"cmd":"fader","slot":103,"page":1,"value":0.5}"#).unwrap();
        assert_eq!(e.state.fader(3), 0.5);
        assert!(cmd(&mut e, r#"{"cmd":"executor_go","slot":107}"#)
            .unwrap_err()
            .contains("page 2 slot 107"));
    }

    #[test]
    fn phaser_drags_are_one_oops_step() {
        let mut e = engine();
        let depth = e.history.len();
        // Phasers are preset content; the editor puts the whole preset.
        let wave = |e: &Engine| {
            e.show
                .presets
                .iter()
                .find(|p| p.phaser().is_some())
                .unwrap()
                .clone()
        };
        let mut p = wave(&e);
        let bpm0 = p.phaser().unwrap().bpm;
        for bpm in [70.0, 80.0, 90.0] {
            p.content.bpm = bpm;
            let c = serde_json::json!({"cmd": "edit", "op": "put_preset", "preset": p});
            cmd(&mut e, &c.to_string()).unwrap();
        }
        assert_eq!(e.history.len(), depth + 1);
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert_eq!(wave(&e).phaser().cloned().unwrap().bpm, bpm0);
    }

    #[test]
    fn edits_and_oops() {
        let mut e = engine();
        let rev = e.show_rev;
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"rename","pool":"group","id":1,"name":"Pars"}"#,
        )
        .unwrap();
        assert_eq!(e.show.group(1).unwrap().name, "Pars");
        assert!(e.show_rev > rev && e.dirty);
        let err = cmd(&mut e, r#"{"cmd":"edit","op":"delete_preset","id":2}"#).unwrap_err();
        assert!(err.contains("still used"), "{err}");
        cmd(
            &mut e,
            r#"{"cmd":"edit_batch","edits":[{"op":"delete_cue","sequence":2,"number":2},{"op":"update_cue","sequence":2,"number":1,"fade":3}]}"#,
        )
        .unwrap();
        assert_eq!(e.show.sequences[1].cues.len(), 1);
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert_eq!(e.show.sequences[1].cues.len(), 2);
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert_eq!(e.show.group(1).unwrap().name, "RGB");
        assert!(cmd(&mut e, r#"{"cmd":"oops"}"#).is_err());
    }

    #[test]
    fn edits_prune_runtime_state() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"select","fixtures":[11,12]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"ColorR","value":1}"#,
        )
        .unwrap();
        cmd(&mut e, r#"{"cmd":"goto","sequence":1,"cue":2}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"delete_fixtures","ids":[11]}"#,
        )
        .unwrap();
        assert_eq!(e.state.programmer.selection, pult_core::fids([12]));
        assert!(!e.state.programmer.values.contains_key(&pult_core::fid(11)));
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"delete_cue","sequence":1,"number":3}"#,
        )
        .unwrap();
        assert!(
            !e.state.playbacks.contains_key(&1),
            "running cue was deleted"
        );
    }

    #[test]
    fn store_group_and_new_show() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"select","fixtures":[31,32]}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"store_group","group":7,"name":"Movers"}"#).unwrap();
        assert_eq!(e.show.group(7).unwrap().fixtures, vec![31, 32]);
        cmd(&mut e, r#"{"cmd":"new_show","name":"Empty"}"#).unwrap();
        assert!(e.show.fixtures.is_empty());
        assert!(e.state.programmer.selection.is_empty());
        assert!(
            cmd(&mut e, r#"{"cmd":"oops"}"#).is_err(),
            "no Oops back to the old show"
        );
    }

    #[test]
    fn new_show_keeps_parts() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"set_ui","key":"views","value":[1]}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"set_ui","key":"macros","value":[2]}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"save_show"}"#).unwrap();
        let fixtures = e.show.fixtures.len();
        let taken = format!(r#"{{"cmd":"new_show","name":" {} "}}"#, e.show.name);
        assert!(cmd(&mut e, &taken).unwrap_err().contains("already exists"));
        assert!(cmd(&mut e, r#"{"cmd":"new_show","name":"  "}"#).is_err());
        cmd(
            &mut e,
            r#"{"cmd":"new_show","name":"Tour","keep":["patch","views"]}"#,
        )
        .unwrap();
        assert_eq!(e.show.name, "Tour");
        assert_eq!(e.show.fixtures.len(), fixtures);
        assert!(e.show.sequences.is_empty());
        assert!(e.show.ui.contains_key("views") && !e.show.ui.contains_key("macros"));
        assert_eq!(e.version, Some(1));
        assert!(!e.dirty);
    }

    #[test]
    fn import_gdtf_over_the_api() {
        use base64::Engine as _;
        use std::io::Write;
        let xml = r#"<GDTF DataVersion="1.2"><FixtureType Name="Par" Manufacturer="Acme"><DMXModes>
            <DMXMode Name="4ch"><DMXChannels>
            <DMXChannel DMXBreak="1" Offset="1"><LogicalChannel Attribute="Dimmer"/></DMXChannel>
            <DMXChannel DMXBreak="1" Offset="2"><LogicalChannel Attribute="ColorAdd_R"/></DMXChannel>
            </DMXChannels></DMXMode></DMXModes></FixtureType></GDTF>"#;
        let mut buf = std::io::Cursor::new(Vec::new());
        let mut w = zip::ZipWriter::new(&mut buf);
        w.start_file("description.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(xml.as_bytes()).unwrap();
        w.finish().unwrap();
        let b64 = base64::engine::general_purpose::STANDARD.encode(buf.into_inner());
        let mut e = engine();
        let r = cmd(
            &mut e,
            &format!(r#"{{"cmd":"import_gdtf","file_base64":"{b64}"}}"#),
        )
        .unwrap();
        assert_eq!(r["fixture_type"], "acme/par");
        assert_eq!(r["modes"][0]["footprint"], 2);
        assert!(e.show.fixture_type("acme/par").is_some());
        assert!(cmd(&mut e, r#"{"cmd":"import_gdtf","file_base64":"bm9wZQ=="}"#).is_err());
    }

    #[test]
    fn group_changes_update_cues_or_wait_for_an_answer() {
        let mut e = engine();
        let rgb4 = |e: &mut Engine| {
            let l = &e.show.sequences[0].cues[0].lines[1];
            e.show.line_targets(l).contains(&pult_core::fid(14))
        };
        let mut g = e.show.group(1).unwrap().clone();
        g.fixtures.retain(|f| f.fixture != 14);
        let put = |g: &pult_core::Group| {
            format!(
                r#"{{"cmd":"edit","op":"put_group","group":{}}}"#,
                serde_json::to_string(g).unwrap()
            )
        };
        // Default: cues follow at once (as before cooked cues).
        cmd(&mut e, &put(&g)).unwrap();
        assert!(e.stale_cues.is_empty());
        assert!(!rgb4(&mut e));
        // Ask: cues are kept and listed until the console answers.
        cmd(&mut e, r#"{"cmd":"set_recook","ask":true}"#).unwrap();
        g.fixtures.push(pult_core::fid(14));
        cmd(&mut e, &put(&g)).unwrap();
        assert_eq!(e.stale_cues.len(), 3);
        assert_eq!(e.snapshot()["stale_cues"][0]["groups"][0], 1);
        assert!(!rgb4(&mut e), "kept as cooked");
        cmd(&mut e, r#"{"cmd":"edit","op":"update_cooked"}"#).unwrap();
        assert!(e.stale_cues.is_empty());
        assert!(rgb4(&mut e));
        // Oops brings the kept state back.
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert_eq!(e.stale_cues.len(), 3);
    }

    #[test]
    fn put_show_rejects_invalid() {
        let mut e = engine();
        let mut bad = sample_show();
        bad.groups[0].fixtures.push(pult_core::fid(12345));
        let c = Command::PutShow {
            show: Box::new(bad),
        };
        assert!(e.apply(c).is_err());
        let mut cooked = sample_show();
        cooked.refresh_cooked();
        assert_eq!(e.show, cooked);
    }

    #[test]
    fn snapshot_has_playback_view() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"executor_go","executor":1}"#).unwrap();
        e.last_frame = Some(e.frame());
        let s = e.snapshot();
        assert_eq!(s["playbacks"][0]["cue_name"], "Warm");
        assert_eq!(s["playbacks"][0]["next_cue_name"], "Blue");
        assert_eq!(s["dmx"]["1"].as_array().unwrap().len(), 512);
    }

    #[test]
    fn controller_bind_learn_and_drive() {
        let mut e = engine();
        // Learn sees the gamepad button the browser forwards.
        cmd(&mut e, r#"{"cmd":"input_learn","on":true}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"input","device":"Pad","control":{"type":"button","index":3},"value":1}"#,
        )
        .unwrap();
        assert_eq!(e.snapshot()["input"]["learned"]["detected"], "button");
        // Binding it ends learn; the button then reaches the screen as a key.
        cmd(&mut e, r#"{"cmd":"input_bind","binding":{"device":"Pad","control":{"type":"button","index":3},"target":{"kind":"key","key":"Please"}}}"#).unwrap();
        assert!(!e.input.learning);
        cmd(
            &mut e,
            r#"{"cmd":"input","device":"Pad","control":{"type":"button","index":3},"value":0}"#,
        )
        .unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"input","device":"Pad","control":{"type":"button","index":3},"value":1}"#,
        )
        .unwrap();
        let evs = std::mem::take(&mut e.screen_events);
        assert_eq!(
            serde_json::to_value(&evs).unwrap(),
            json!([{"target":"key","key":"Please","pressed":true}])
        );
        // Binding the same control again replaces it; Oops brings it back.
        cmd(&mut e, r#"{"cmd":"input_bind","binding":{"device":"Pad","control":{"type":"button","index":3},"target":{"kind":"blackout"}}}"#).unwrap();
        assert_eq!(e.show.input.bindings.len(), 1);
        cmd(&mut e, r#"{"cmd":"oops"}"#).unwrap();
        assert!(matches!(
            e.show.input.bindings[0].target,
            pult_core::input::InputTarget::Key { .. }
        ));
        cmd(
            &mut e,
            r#"{"cmd":"input_unbind","device":"Pad","control":{"type":"button","index":3}}"#,
        )
        .unwrap();
        assert!(e.show.input.bindings.is_empty());
        assert_eq!(e.snapshot()["input"]["devices"][0]["name"], "Pad");
    }

    #[test]
    fn store_default_sets_the_home_position() {
        use pult_core::{fid, Attribute};
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"select","fixtures":[31]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Tilt","value":0.7}"#,
        )
        .unwrap();
        cmd(&mut e, r#"{"cmd":"store_default"}"#).unwrap();
        let f = e.show.fixtures.iter().find(|f| f.id == fid(31)).unwrap();
        assert_eq!(f.defaults[&0][&Attribute::Tilt], 0.7);
        // Nothing drives it any more: it rests at its own default.
        cmd(&mut e, r#"{"cmd":"clear_all"}"#).unwrap();
        let t = e.now();
        let out = pult_core::render::resolve(&e.show, &e.state, t);
        let dmx = pult_core::render::encode(&e.show, &out);
        let f = e.show.fixtures.iter().find(|f| f.id == fid(31)).unwrap();
        let (_, mode) = e.show.fixture_mode(f).unwrap();
        let ch = mode
            .channels
            .iter()
            .find(|c| c.attribute == Attribute::Tilt)
            .unwrap();
        let p = f.patch.unwrap();
        let byte = dmx[&p.universe][p.address as usize - 1 + ch.offset as usize];
        assert!(byte.abs_diff(178) <= 1, "tilt byte {byte}, want 70 %");
        // At Default puts it in the programmer.
        cmd(&mut e, r#"{"cmd":"select","fixtures":[31]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Tilt","value":0.2}"#,
        )
        .unwrap();
        cmd(&mut e, r#"{"cmd":"at_default","attributes":["Tilt"]}"#).unwrap();
        assert_eq!(e.state.programmer.values[&fid(31)][&Attribute::Tilt], 0.7);
        // /Remove: back to the fixture type's default.
        cmd(&mut e, r#"{"cmd":"store_default","remove":true}"#).unwrap();
        let f = e.show.fixtures.iter().find(|f| f.id == fid(31)).unwrap();
        assert!(f.defaults.is_empty());
        cmd(&mut e, r#"{"cmd":"at_default","attributes":["Tilt"]}"#).unwrap();
        assert_eq!(e.state.programmer.values[&fid(31)][&Attribute::Tilt], 0.5);
    }

    #[test]
    fn store_default_takes_called_presets() {
        use pult_core::{fid, Attribute};
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"select","fixtures":[31]}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Tilt","value":0.3}"#,
        )
        .unwrap();
        cmd(&mut e, r#"{"cmd":"store_preset","preset":"2.40"}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"clear_all"}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"select","fixtures":[31]}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"apply_preset","preset":"2.40"}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"store_default"}"#).unwrap();
        let f = e.show.fixtures.iter().find(|f| f.id == fid(31)).unwrap();
        assert_eq!(f.defaults[&0][&Attribute::Tilt], 0.3);
        let pid = e
            .show
            .presets
            .iter()
            .find(|p| p.address() == "2.40")
            .unwrap()
            .id;
        assert_eq!(f.default_presets[&0][&Attribute::Tilt], pid);
        // A typed value drops the link.
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Tilt","value":0.6}"#,
        )
        .unwrap();
        cmd(&mut e, r#"{"cmd":"store_default"}"#).unwrap();
        let f = e.show.fixtures.iter().find(|f| f.id == fid(31)).unwrap();
        assert_eq!(f.defaults[&0][&Attribute::Tilt], 0.6);
        assert!(f.default_presets.is_empty());
        // Parameter List reset of one attribute.
        cmd(
            &mut e,
            r#"{"cmd":"edit","op":"remove_default","fixtures":[31],"attributes":["Tilt"]}"#,
        )
        .unwrap();
        let f = e.show.fixtures.iter().find(|f| f.id == fid(31)).unwrap();
        assert!(f.defaults.is_empty());
    }

    #[test]
    fn programming_depth_commands() {
        let mut e = engine();
        cmd(&mut e, r#"{"cmd":"select_group","group":2}"#).unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"Pan","value":0.9}"#,
        )
        .unwrap();
        cmd(
            &mut e,
            r#"{"cmd":"set_attribute","attribute":"ColorR","value":0.9}"#,
        )
        .unwrap();
        cmd(&mut e, r#"{"cmd":"programmer_timing","from":0,"to":2}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"release","attributes":["Dimmer"]}"#).unwrap();
        let r = cmd(
            &mut e,
            r#"{"cmd":"store_cue","sequence":2,"number":3,"filter":["position","dimmer"]}"#,
        )
        .unwrap();
        assert_eq!(r["cue"], 3.0);
        let sheet = cmd(&mut e, r#"{"cmd":"track_sheet","sequence":2}"#).unwrap();
        let c3 = &sheet[2];
        assert!((c3["own"]["31"]["Pan"].as_f64().unwrap() - 0.9).abs() < 1e-6);
        assert!(c3["own"]["31"].get("ColorR").is_none());
        assert_eq!(c3["released"]["31"][0], "Dimmer");
        // Group 2 is still the selection: its inverse is empty.
        cmd(&mut e, r#"{"cmd":"invert"}"#).unwrap();
        assert!(e.state.programmer.selection.is_empty());
        cmd(&mut e, r#"{"cmd":"select","fixtures":[31]}"#).unwrap();
        cmd(&mut e, r#"{"cmd":"invert"}"#).unwrap();
        assert_eq!(e.state.programmer.selection.len(), 9);
        let r = cmd(
            &mut e,
            r#"{"cmd":"edit","op":"block_cue","sequence":2,"number":3}"#,
        )
        .unwrap();
        assert!(r["lines"].as_u64().unwrap() > 0);
    }
}
