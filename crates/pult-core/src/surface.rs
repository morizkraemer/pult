//! Surfaces (14 Dec 2026, thread "Unify executors the MA3 way"): the
//! executors a show has come from the surfaces built in Menu >
//! Controllers, hardware (F1, X-Touch …) or touch only (a button page, a
//! fader bank). Every control group on a surface is one executor: a key,
//! a fader + key or a knob + key, numbered in reading order from the
//! surface's number (surface n = executors n01-n99).
//!
//! The surfaces themselves are UI data (`ui["controllers"]`, see
//! ui/src/lib/controllers.ts); the engine only makes the defaults and
//! converts old controller drawings.

use crate::model::Show;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Id of the default touch fader bank.
pub const FADERS_ID: &str = "faders";
/// Id of the default touch button page.
pub const BUTTONS_ID: &str = "buttons";

fn list(ui: &BTreeMap<String, Value>) -> Vec<Value> {
    ui.get("controllers")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default()
}

fn next_number(list: &[Value]) -> u64 {
    list.iter()
        .filter_map(|c| c.get("number").and_then(|n| n.as_u64()))
        .max()
        .unwrap_or(0)
        + 1
}

/// Controller drawings from before surfaces: each gets a surface number
/// (in list order) and keeps only its extras; strips, banks and pad
/// sections are gone (every control is an executor now).
pub fn convert_controllers(ui: &mut BTreeMap<String, Value>) {
    let mut l = list(ui);
    if l.is_empty() {
        return;
    }
    for (i, c) in l.iter_mut().enumerate() {
        let Some(o) = c.as_object_mut() else { continue };
        if o.get("number").and_then(|n| n.as_u64()).is_none() {
            o.insert("number".into(), json!(i + 1));
        }
        if let Some(secs) = o.get_mut("sections").and_then(|s| s.as_array_mut()) {
            secs.retain(|s| s.get("kind").and_then(|k| k.as_str()) == Some("extras"));
        }
    }
    ui.insert("controllers".into(), Value::Array(l));
}

fn faders(number: u64) -> Value {
    let mut ctls = vec![];
    for i in 0..10 {
        ctls.push(json!({ "id": format!("f{i}"), "kind": "fader", "x": i, "y": 0 }));
        ctls.push(json!({ "id": format!("k{i}"), "kind": "key", "x": i, "y": 1 }));
    }
    json!({ "id": FADERS_ID, "name": "Faders", "device": "", "touch": true, "number": number, "ctls": ctls, "sections": [] })
}

fn buttons(number: u64) -> Value {
    let mut ctls = vec![];
    for y in 0..4 {
        for x in 0..8 {
            ctls.push(json!({ "id": format!("b{}", y * 8 + x), "kind": "key", "x": x, "y": y }));
        }
    }
    json!({ "id": BUTTONS_ID, "name": "Buttons", "device": "", "touch": true, "number": number, "ctls": ctls, "sections": [] })
}

/// Adds the default touch surfaces the show doesn't have yet: Faders (10
/// faders with a key under each) and Buttons (8 x 4 keys). Controller
/// rings move on Buttons.
pub fn add_default_surfaces(show: &mut Show) {
    let mut l = list(&show.ui);
    let has = |l: &[Value], id: &str| {
        l.iter()
            .any(|c| c.get("id").and_then(|v| v.as_str()) == Some(id))
    };
    if !has(&l, FADERS_ID) {
        let n = next_number(&l);
        l.push(faders(n));
    }
    if !has(&l, BUTTONS_ID) {
        let n = next_number(&l);
        l.push(buttons(n));
        show.input.ring_first = Some((n * 100 + 1) as u16);
        show.input.button_grid = (8 != crate::input::BUTTON_GRID).then_some(8);
    }
    show.ui.insert("controllers".into(), Value::Array(l));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_show_has_faders_and_buttons() {
        let s = Show::empty("x");
        let l = list(&s.ui);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0]["id"], "faders");
        assert_eq!(l[0]["number"], 1);
        assert_eq!(l[1]["number"], 2);
        assert_eq!(s.input.ring_first, Some(201));
    }

    #[test]
    fn old_controllers_keep_their_order_and_extras() {
        let mut s = Show::empty("x");
        s.ui.clear();
        s.executor_layout = 0;
        s.ui.insert(
            "controllers".into(),
            json!([{ "id": "k1", "name": "F1", "device": "Traktor Kontrol F1", "ctls": [],
                "sections": [{ "id": "strips", "kind": "strips" }, { "id": "extras", "kind": "extras", "ctls": [] }] }]),
        );
        s.executors.push(crate::model::Executor {
            release: Default::default(),
            travel: Default::default(),
            id: 1,
            page: 1,
            slot: 1,
            assignment: crate::model::Assignment::Empty,
            fader: Default::default(),
            keys: vec![],
            fixed: false,
            turns: Default::default(),
        });
        assert!(s.migrate_surfaces());
        assert!(s.executors.is_empty());
        let l = list(&s.ui);
        assert_eq!(l.len(), 3);
        assert_eq!(l[0]["number"], 1);
        assert_eq!(l[0]["sections"].as_array().unwrap().len(), 1);
        assert_eq!(l[1]["id"], "faders");
        assert_eq!(l[2]["number"], 3);
        assert_eq!(s.input.ring_first, Some(301));
        assert!(!s.migrate_surfaces());
    }
}
