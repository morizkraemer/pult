//! Connected screens and what each device may do (MA3-style user rights).
//! A device is a computer or tablet: its browser keeps an id, `station.json`
//! keeps its name and rights, so they hold for every screen it opens, in
//! every show, also after it was away. A new device has Full. Connections
//! from this machine (loopback) always have Full, so the console itself can
//! never be locked out.
//!
//! This is a guard against mistakes on a phone or tablet, not security: a
//! browser that clears its data is a new device, and a connection that never sends
//! `identify` (the debug page, scripts) has Full. Program screens may Oops,
//! which also undoes a Full screen's last edit.

use crate::station::Station;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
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
    /// What it says it is, and the id its browser keeps.
    pub device: String,
    pub key: Option<String>,
}

pub type Clients = Arc<Mutex<BTreeMap<u64, ClientInfo>>>;

/// What the device of a connection may do.
pub fn rights_of(station: &Station, c: &ClientInfo) -> Rights {
    let device = c.key.as_ref().and_then(|k| station.devices.get(k));
    match device {
        Some(d) if !c.local => d.rights,
        _ => Rights::Full,
    }
}

/// The devices for Menu > Devices: connected ones first, then by last seen.
pub fn device_list(station: &Station, clients: &BTreeMap<u64, ClientInfo>) -> Value {
    let mut list: Vec<_> = station
        .devices
        .iter()
        .map(|(id, d)| {
            let on: Vec<_> = clients
                .values()
                .filter(|c| c.key.as_ref() == Some(id))
                .collect();
            let mut screens: Vec<u16> = on.iter().filter_map(|c| c.screen).collect();
            screens.sort_unstable();
            screens.dedup();
            (
                std::cmp::Reverse((!on.is_empty(), d.seen)),
                json!({ "id": id, "name": d.name, "kind": d.kind, "rights": d.rights, "seen": d.seen,
                    "online": !on.is_empty(), "local": on.iter().any(|c| c.local),
                    "addr": on.first().map(|c| &c.addr), "screens": screens }),
            )
        })
        .collect();
    list.sort_by_key(|(order, _)| *order);
    Value::Array(list.into_iter().map(|(_, d)| d).collect())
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
    "list_devices",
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
    "sequence_fn",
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

/// Commands only Full may send (besides patch edits).
/// Controller mapping is part of Setup.
const FULL_CMDS: &[&str] = &[
    "set_device",
    "forget_device",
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
        assert!(check(r, &json!({"cmd":"set_device","device":"a"}), Some(3)).is_err());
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
        assert!(check(r, &json!({"cmd":"set_device","device":"a"}), Some(2)).is_err());
        assert!(check(r, &json!({"cmd":"load_show"}), Some(2)).is_err());
        assert!(check(r, &json!({"cmd":"library_download"}), Some(2)).is_err());
    }

    #[test]
    fn rights_belong_to_the_device() {
        let mut station = Station::default();
        station.devices.insert(
            "ipad".into(),
            crate::station::Device {
                kind: "iPad".into(),
                rights: Rights::Playback,
                ..Default::default()
            },
        );
        let on = |key: Option<&str>, screen, local| ClientInfo {
            id: 1,
            addr: "10.0.0.2".into(),
            local,
            screen: Some(screen),
            device: "iPad".into(),
            key: key.map(Into::into),
        };
        // On every screen it opens; other devices on the same screen are free.
        assert_eq!(
            rights_of(&station, &on(Some("ipad"), 3, false)),
            Rights::Playback
        );
        assert_eq!(
            rights_of(&station, &on(Some("ipad"), 1, false)),
            Rights::Playback
        );
        assert_eq!(
            rights_of(&station, &on(Some("mac"), 3, false)),
            Rights::Full
        );
        assert_eq!(rights_of(&station, &on(None, 3, false)), Rights::Full);
        assert_eq!(
            rights_of(&station, &on(Some("ipad"), 3, true)),
            Rights::Full
        );
        // Away: still listed, with its rights.
        let list = device_list(&station, &BTreeMap::new());
        assert_eq!(list[0]["rights"], "playback");
        assert_eq!(list[0]["online"], false);
    }
}
