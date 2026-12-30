//! Fixture library commands. They may download, so they run on their own
//! task instead of under the engine lock; only the final `put_fixture_type`
//! goes through the engine like every other show edit (and Oops undoes it).
//!
//! - `library_search {query, sources?}`: local library, plus Open Fixture
//!   Library and GDTF Share when online. `sources` limits it, e.g. `["local"]`.
//! - `library_import {source, key}`: fetch a hit into the show (and the local
//!   library).
//! - `import_gdtf {file_base64, name?}`: a .gdtf file by hand; also kept in
//!   the local library.
//! - `library_settings`: GDTF Share user and whether a password is set.
//! - `library_set_settings {gdtf_share_user?, gdtf_share_password?}`.

use crate::api::{AppState, Command};
use pult_core::edit::Edit;
use pult_library::{Entry, Library, Settings, SourceKind};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum LibraryCommand {
    LibrarySearch {
        #[serde(default)]
        query: String,
        #[serde(default)]
        sources: Vec<SourceKind>,
    },
    /// `key` as in the search hit (`id` is taken by the request id).
    LibraryImport {
        source: SourceKind,
        key: String,
    },
    ImportGdtf {
        file_base64: String,
        name: Option<String>,
    },
    LibrarySettings,
    LibrarySetSettings {
        gdtf_share_user: Option<String>,
        /// Absent keeps the stored password; "" clears it.
        gdtf_share_password: Option<String>,
    },
}

/// Is this raw request one of ours?
pub fn is_library_command(raw: &Value) -> bool {
    matches!(raw.get("cmd").and_then(Value::as_str), Some(c) if c.starts_with("library_") || c == "import_gdtf")
}

pub async fn run(state: &AppState, cmd: LibraryCommand) -> Result<Value, String> {
    let lib = &state.library;
    match cmd {
        LibraryCommand::LibrarySearch { query, sources } => {
            Ok(json!(lib.search(&query, &sources).await))
        }
        LibraryCommand::LibraryImport { source, key } => {
            let entry = lib.fetch(source, &key).await.map_err(|e| e.to_string())?;
            put_in_show(state, entry)
        }
        LibraryCommand::ImportGdtf { file_base64, name } => {
            use base64::Engine as _;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(file_base64.trim())
                .map_err(|e| format!("bad base64: {e}"))?;
            let name = name.unwrap_or_else(|| "file.gdtf".into());
            let entry = lib.import_file(&name, &bytes).map_err(|e| e.to_string())?;
            put_in_show(state, entry)
        }
        LibraryCommand::LibrarySettings => Ok(settings_view(lib)),
        LibraryCommand::LibrarySetSettings {
            gdtf_share_user,
            gdtf_share_password,
        } => {
            let mut s: Settings = lib.settings();
            if let Some(u) = gdtf_share_user {
                s.gdtf_share.user = u.trim().to_string();
            }
            if let Some(p) = gdtf_share_password {
                s.gdtf_share.password = p;
            }
            lib.set_settings(&s).await.map_err(|e| e.to_string())?;
            Ok(settings_view(lib))
        }
    }
}

fn settings_view(lib: &Library) -> Value {
    let s = lib.settings();
    json!({
        "gdtf_share": { "user": s.gdtf_share.user, "password_set": !s.gdtf_share.password.is_empty() },
        "dir": lib.dir().display().to_string(),
    })
}

/// Copies the type into the show, so the show stays self-contained.
fn put_in_show(state: &AppState, entry: Entry) -> Result<Value, String> {
    let ft = entry.fixture_type;
    let mut e = crate::engine::lock(&state.engine);
    e.library_changed(&ft.id);
    let replaced = e.show.fixture_type(&ft.id).is_some();
    let summary = json!({
        "fixture_type": ft.id,
        "manufacturer": ft.manufacturer,
        "name": ft.name,
        "modes": ft.modes.iter().map(|m| json!({"name": m.name, "footprint": m.footprint})).collect::<Vec<_>>(),
        "replaced": replaced,
        "source": entry.source,
    });
    e.apply(Command::Edit {
        edit: Edit::PutFixtureType { fixture_type: ft },
    })?;
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use pult_core::sample::sample_show;
    use pult_core::showfile::ShowStore;
    use std::io::{Cursor, Write};
    use std::sync::{Arc, Mutex};

    fn state(name: &str) -> AppState {
        let dir = std::env::temp_dir().join(format!("pultd-lib-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let engine = Engine::new(sample_show(), ShowStore::new(dir.join("shows")), None);
        AppState {
            clients: Default::default(),
            engine: Arc::new(Mutex::new(engine)),
            events: tokio::sync::broadcast::channel(4).0,
            snapshot: Default::default(),
            changed: Default::default(),
            frames: tokio::sync::broadcast::channel(crate::output::FRAMES_KEPT).0,
            library: Arc::new(Library::new(dir.join("library"))),
            decks: crate::decks::Decks::new(),
            ui: None,
        }
    }

    fn gdtf() -> String {
        use base64::Engine as _;
        let xml = r#"<GDTF DataVersion="1.2"><FixtureType Name="Par" Manufacturer="Acme"><DMXModes>
            <DMXMode Name="Std"><DMXChannels>
            <DMXChannel DMXBreak="1" Offset="1"><LogicalChannel Attribute="Dimmer"/></DMXChannel>
            </DMXChannels></DMXMode></DMXModes></FixtureType></GDTF>"#;
        let mut buf = Cursor::new(Vec::new());
        let mut w = zip::ZipWriter::new(&mut buf);
        w.start_file("description.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(xml.as_bytes()).unwrap();
        w.finish().unwrap();
        base64::engine::general_purpose::STANDARD.encode(buf.into_inner())
    }

    async fn send(st: &AppState, text: &str) -> Value {
        crate::api::handle_async(st, text).await
    }

    #[tokio::test]
    async fn manual_gdtf_goes_into_show_and_library() {
        let st = state("manual");
        let r = send(
            &st,
            &format!(
                r#"{{"id":1,"cmd":"import_gdtf","file_base64":"{}","name":"par.gdtf"}}"#,
                gdtf()
            ),
        )
        .await;
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["data"]["fixture_type"], "acme/par");
        assert_eq!(r["data"]["replaced"], false);
        assert!(st
            .engine
            .lock()
            .unwrap()
            .show
            .fixture_type("acme/par")
            .is_some());

        // Gone from the show (Oops), but the library still has it offline.
        crate::engine::lock(&st.engine)
            .apply(Command::Oops)
            .unwrap();
        assert!(st
            .engine
            .lock()
            .unwrap()
            .show
            .fixture_type("acme/par")
            .is_none());
        let r = send(
            &st,
            r#"{"id":2,"cmd":"library_search","query":"acme","sources":["local"]}"#,
        )
        .await;
        assert_eq!(r["data"]["hits"][0]["key"], "acme/par", "{r}");
        let r = send(
            &st,
            r#"{"id":3,"cmd":"library_import","source":"local","key":"acme/par"}"#,
        )
        .await;
        assert_eq!(r["ok"], true, "{r}");
        assert!(st
            .engine
            .lock()
            .unwrap()
            .show
            .fixture_type("acme/par")
            .is_some());
        let _ = std::fs::remove_dir_all(st.library.dir().parent().unwrap());
    }

    #[tokio::test]
    async fn settings_never_return_the_password() {
        let st = state("settings");
        let r = send(&st, r#"{"id":1,"cmd":"library_set_settings","gdtf_share_user":"me","gdtf_share_password":"secret"}"#).await;
        assert_eq!(r["data"]["gdtf_share"]["user"], "me", "{r}");
        assert_eq!(r["data"]["gdtf_share"]["password_set"], true);
        assert!(!r.to_string().contains("secret"));
        let r = send(
            &st,
            r#"{"id":2,"cmd":"library_set_settings","gdtf_share_user":"you"}"#,
        )
        .await;
        assert_eq!(
            r["data"]["gdtf_share"]["password_set"], true,
            "password kept"
        );
        let r = send(
            &st,
            r#"{"id":3,"cmd":"library_import","source":"gdtf_share","key":"x"}"#,
        )
        .await;
        assert_eq!(r["ok"], false);
        let _ = std::fs::remove_dir_all(st.library.dir().parent().unwrap());
    }
}
