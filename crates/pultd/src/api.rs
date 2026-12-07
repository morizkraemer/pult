//! WebSocket control API. JSON in both directions; see README for the full
//! list. Requests look like `{"id": 7, "cmd": "go", "sequence": 1}`; the
//! engine answers `{"type": "reply", "id": 7, "ok": true, "data": …}` and
//! pushes `{"type": "state", …}` to every client ~10 times a second, plus
//! `{"type": "show", "show": …}` whenever the show changes.

use crate::engine::Shared;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::{Html, IntoResponse};
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use pult_core::edit::{Edit, PresetScope, StoreMode};
use pult_core::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::broadcast;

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
    SaveShow,
    ListVersions {
        name: Option<String>,
    },
    LoadShow {
        name: Option<String>,
        version: Option<u32>,
    },
    NewShow {
        name: String,
    },
    /// All saved shows: slug, name, latest version.
    ListShows,
    /// This machine's IPv4 interfaces, for picking the output interface.
    ListInterfaces,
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
    /// Relative change from an encoder, e.g. `delta: 0.01`.
    NudgeAttribute {
        attribute: Attribute,
        delta: f32,
    },
    /// `preset`: an id (3) or an MA3 address ("4.11").
    ApplyPreset {
        preset: PresetRef,
    },
    ApplyPhaser {
        phaser: PhaserId,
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
        cue: Option<f32>,
    },
    UpdatePreset {
        preset: PresetRef,
    },
    StoreCue {
        sequence: SequenceId,
        number: Option<f32>,
        name: Option<String>,
        fade: Option<f32>,
        #[serde(default)]
        mode: StoreMode,
        /// Tracking sequences: keep the next cue as it was (MA3 Cue Only).
        #[serde(default)]
        cue_only: bool,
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
        /// selective (default), global (per fixture type), universal.
        #[serde(default)]
        scope: PresetScope,
        /// On an existing preset: merge (default), overwrite, remove, create.
        #[serde(default)]
        mode: Option<StoreMode>,
    },
    /// MA3 Edit Cue: the cue's lines replace the programmer.
    LoadCue {
        sequence: SequenceId,
        number: f32,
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
        cue: Option<f32>,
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
    Fader {
        #[serde(flatten)]
        at: ExecRef,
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
    GetState,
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
    pub events: broadcast::Sender<String>,
    pub library: std::sync::Arc<pult_library::Library>,
}

/// `/ws` is the API, `/debug` the bare debug page. Everything else is the
/// built web UI when there is one, else the debug page at `/`.
pub fn router(state: AppState, ui_dir: Option<std::path::PathBuf>) -> Router {
    let debug = || async { Html(include_str!("../static/debug.html")) };
    let r = Router::new()
        .route("/ws", get(ws_handler))
        .route("/debug", get(debug));
    let r = match ui_dir {
        Some(dir) => r.fallback_service(tower_http::services::ServeDir::new(dir)),
        None => r.route("/", get(debug)),
    };
    r.with_state(state)
}

/// Pushes state snapshots (25 Hz) and show changes to all clients.
pub async fn broadcaster(state: AppState) {
    let mut tick = tokio::time::interval(Duration::from_millis(40));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut last_rev = 0;
    loop {
        tick.tick().await;
        if state.events.receiver_count() == 0 {
            continue;
        }
        let (snapshot, show) = {
            let e = state.engine.lock().unwrap();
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
        let _ = state.events.send(snapshot.to_string());
    }
}

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| client(socket, state))
}

async fn client(socket: WebSocket, state: AppState) {
    let (mut tx, mut rx) = socket.split();
    let mut events = state.events.subscribe();

    let hello = {
        let e = state.engine.lock().unwrap();
        json!({ "type": "hello", "engine": "pult", "version": env!("CARGO_PKG_VERSION"), "rev": e.show_rev, "show": e.show })
    };
    if tx
        .send(Message::Text(hello.to_string().into()))
        .await
        .is_err()
    {
        return;
    }

    // Replies from commands that run on their own task (library downloads),
    // so a slow download never holds up this client's other traffic.
    let (late_tx, mut late_rx) = tokio::sync::mpsc::unbounded_channel::<Value>();
    loop {
        tokio::select! {
            msg = rx.next() => {
                let Some(Ok(msg)) = msg else { break };
                let text = match msg {
                    Message::Text(t) => t.to_string(),
                    Message::Close(_) => break,
                    _ => continue,
                };
                if is_slow(&text) {
                    let (state, late_tx) = (state.clone(), late_tx.clone());
                    tokio::spawn(async move {
                        let _ = late_tx.send(handle_async(&state, &text).await);
                    });
                    continue;
                }
                let reply = handle(&state, &text);
                if tx.send(Message::Text(reply.to_string().into())).await.is_err() {
                    break;
                }
            }
            Some(reply) = late_rx.recv() => {
                if tx.send(Message::Text(reply.to_string().into())).await.is_err() {
                    break;
                }
            }
            ev = events.recv() => match ev {
                Ok(text) => {
                    if tx.send(Message::Text(text.into())).await.is_err() {
                        break;
                    }
                }
                // A slow client skips snapshots rather than stalling anyone.
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            },
        }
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

pub fn handle(state: &AppState, text: &str) -> Value {
    let raw: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => {
            return json!({ "type": "reply", "id": null, "ok": false, "error": format!("bad json: {e}") })
        }
    };
    let id = raw.get("id").cloned().unwrap_or(Value::Null);
    let cmd: Command = match serde_json::from_value(raw) {
        Ok(c) => c,
        Err(e) => {
            return json!({ "type": "reply", "id": id, "ok": false, "error": format!("bad command: {e}") })
        }
    };
    if matches!(cmd, Command::Ping) {
        return json!({ "type": "reply", "id": id, "ok": true, "data": null });
    }
    let result = state.engine.lock().unwrap().apply(cmd);
    match result {
        Ok(data) => json!({ "type": "reply", "id": id, "ok": true, "data": data }),
        Err(err) => json!({ "type": "reply", "id": id, "ok": false, "error": err }),
    }
}
