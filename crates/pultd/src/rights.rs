//! Connected screens and what each may do (MA3-style user rights, kept per
//! screen number). Rights live in the show as `ui.rights = {"3": "playback"}`;
//! a missing entry is Full. Connections from this machine (loopback) always
//! have Full, so the console itself can never be locked out.
//!
//! This is a guard against mistakes on a phone or tablet, not security: a
//! device picks its own screen number, and a connection that never sends
//! `identify` (the debug page, scripts) has Full. Program screens may Oops,
//! which also undoes a Full screen's last edit.

use pult_core::Show;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Rights {
    /// Everything, also Patch, output, show files and rights.
    #[default]
    Full,
    /// Programmer, store and edits; no Patch, output, show loading or rights.
    Program,
    /// Executors, faders, Go/Back, view recall; nothing stored.
    Playback,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClientInfo {
    pub id: u64,
    pub addr: String,
    /// Connected from this machine.
    pub local: bool,
    pub screen: Option<u16>,
    pub device: String,
    pub rights: Rights,
    /// The page is in the foreground (`screen_visible`).
    pub visible: bool,
}

pub type Clients = Arc<Mutex<BTreeMap<u64, ClientInfo>>>;

/// Rights of a screen number by the show's settings.
pub fn screen_rights(show: &Show, screen: Option<u16>, local: bool) -> Rights {
    if local {
        return Rights::Full;
    }
    let Some(n) = screen else { return Rights::Full };
    show.ui
        .get("rights")
        .and_then(|m| m.get(n.to_string()))
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default()
}

/// Edit ops that change the patch or output (Setup rights).
const PATCH_OPS: &[&str] = &[
    "set_output",
    "put_fixture_type",
    "delete_fixture_type",
    "add_fixtures",
    "put_fixture",
    "patch",
    "delete_fixtures",
    "renumber_fixture",
    "renumber_fixtures",
    "put_dmx_curve",
    "delete_dmx_curve",
    "set_dmx_curve",
    "rename_show",
];

/// Commands a Playback-only screen may send.
const PLAYBACK_CMDS: &[&str] = &[
    "ping",
    "identify",
    "list_clients",
    "get_show",
    "get_state",
    "list_shows",
    "list_versions",
    "read_show",
    "track_sheet",
    "go",
    "back",
    "goto",
    "load",
    "off",
    "pause",
    "flash",
    "executor_go",
    "executor_back",
    "executor_off",
    "executor_pause",
    "executor_flash",
    "executor_key",
    "executor_fn",
    "exec_turn",
    "fader",
    "fader_release",
    "page",
    "grand_master",
    "blackout",
    // Whoever is at a playback screen hands the lights to another console
    // and takes them back.
    "output",
    "learn",
    "speed_bpm",
    "bpm_source",
    "speed_level",
    "speed1",
    "rate1",
    // A controller (gamepad, MIDI) on a playback device drives executors.
    "input",
    "input_grab",
    "display_config",
    // Anyone may lock and unlock (MA3 desk lock needs no rights).
    "lock",
    "midi_in",
    "hid_in",
    "remote_devices",
];

/// Commands only Full may send (besides patch edits and `set_ui rights`).
/// Controller mapping is part of Setup.
const FULL_CMDS: &[&str] = &[
    "output_away",
    "put_show",
    "load_show",
    "new_show",
    "import_show",
    "import_gdtf",
    "set_input",
    "input_bind",
    "input_unbind",
    "input_reset_device",
    "input_learn",
];

/// Ok when `rights` allow the raw request `raw` from `screen`, else why not.
pub fn check(rights: Rights, raw: &Value, screen: Option<u16>) -> Result<(), String> {
    if rights == Rights::Full {
        return Ok(());
    }
    let cmd = raw.get("cmd").and_then(Value::as_str).unwrap_or("");
    let ui_key = || raw.get("key").and_then(Value::as_str).unwrap_or("");
    let denied = || {
        Err(format!(
            "{cmd}: not allowed on this screen ({})",
            name(rights)
        ))
    };
    match rights {
        Rights::Full => Ok(()),
        Rights::Playback => {
            if PLAYBACK_CMDS.contains(&cmd) {
                return Ok(());
            }
            // Recalling a view writes this screen's own layout.
            if cmd == "set_ui" && screen.is_some_and(|n| ui_key() == format!("screen.{n}")) {
                return Ok(());
            }
            denied()
        }
        Rights::Program => {
            if FULL_CMDS.contains(&cmd) || cmd.starts_with("library_") {
                return denied();
            }
            if cmd == "set_ui" && ui_key() == "rights" {
                return denied();
            }
            let ops: Vec<&Value> = match cmd {
                "edit" => vec![raw],
                "edit_batch" => raw
                    .get("edits")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().collect())
                    .unwrap_or_default(),
                _ => vec![],
            };
            if ops
                .iter()
                .any(|e| PATCH_OPS.contains(&e.get("op").and_then(Value::as_str).unwrap_or("")))
            {
                return denied();
            }
            Ok(())
        }
    }
}

fn name(r: Rights) -> &'static str {
    match r {
        Rights::Full => "Full",
        Rights::Program => "Program",
        Rights::Playback => "Playback only",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn playback_only_plays() {
        let r = Rights::Playback;
        assert!(check(r, &json!({"cmd":"executor_go","slot":1}), Some(3)).is_ok());
        assert!(check(r, &json!({"cmd":"select","fixtures":[1]}), Some(3)).is_err());
        assert!(check(r, &json!({"cmd":"store_cue","sequence":1}), Some(3)).is_err());
        assert!(check(
            r,
            &json!({"cmd":"set_ui","key":"screen.3","value":{}}),
            Some(3)
        )
        .is_ok());
        assert!(check(
            r,
            &json!({"cmd":"set_ui","key":"screen.1","value":{}}),
            Some(3)
        )
        .is_err());
        assert!(check(
            r,
            &json!({"cmd":"set_ui","key":"rights","value":{}}),
            Some(3)
        )
        .is_err());
    }

    #[test]
    fn program_cannot_patch() {
        let r = Rights::Program;
        assert!(check(r, &json!({"cmd":"store_cue","sequence":1}), Some(2)).is_ok());
        assert!(check(
            r,
            &json!({"cmd":"edit","op":"put_group","group":{}}),
            Some(2)
        )
        .is_ok());
        assert!(check(r, &json!({"cmd":"edit_batch","edits":[{"op":"put_group"},{"op":"delete_fixtures","ids":[1]}]}), Some(2)).is_err());
        assert!(check(
            r,
            &json!({"cmd":"set_ui","key":"rights","value":{}}),
            Some(2)
        )
        .is_err());
        assert!(check(r, &json!({"cmd":"load_show"}), Some(2)).is_err());
        assert!(check(r, &json!({"cmd":"library_download"}), Some(2)).is_err());
    }

    #[test]
    fn rights_from_the_show() {
        let mut show = Show::empty("t");
        show.ui
            .insert("rights".into(), json!({"3": "playback", "2": "program"}));
        assert_eq!(screen_rights(&show, Some(3), false), Rights::Playback);
        assert_eq!(screen_rights(&show, Some(2), false), Rights::Program);
        assert_eq!(screen_rights(&show, Some(1), false), Rights::Full);
        assert_eq!(screen_rights(&show, Some(3), true), Rights::Full);
        assert_eq!(screen_rights(&show, None, false), Rights::Full);
    }
}
