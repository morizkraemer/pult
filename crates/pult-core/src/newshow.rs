//! MA3 New Show: a fresh show that keeps chosen parts of the current one.
//!
//! MA3's New Show pop-up has four checkboxes, Clear Show Data, Clear Local
//! Settings, Clear Output Stations and Clear DMX Protocols; whatever is not
//! cleared is carried over. Pult keeps the same segments and splits two
//! common needs out of Show Data: the patch (same rig, new show) and the
//! views (same desk layout).

use crate::model::Show;
use serde::{Deserialize, Serialize};

/// A part of the show that New Show can keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShowPart {
    /// Everything programmed: groups, presets, shapes, sequences, cues,
    /// executors, pages, macros, layouts, gels. Implies `Patch` (all of it
    /// refers to fixtures).
    ShowData,
    /// Fixture types and fixtures (with addresses, positions, inverts,
    /// home values).
    Patch,
    /// The View pool and each screen's windows, view buttons and bars.
    Views,
    /// Screen rights (MA3 Local Settings).
    LocalSettings,
    /// Controller mappings and DMX input (MA3 Output Stations hold the MIDI
    /// setup).
    Controllers,
    /// Art-Net / sACN routes and the output interface (MA3 DMX Protocols).
    DmxProtocols,
}

impl ShowPart {
    pub const ALL: [ShowPart; 6] = [
        ShowPart::ShowData,
        ShowPart::Patch,
        ShowPart::Views,
        ShowPart::LocalSettings,
        ShowPart::Controllers,
        ShowPart::DmxProtocols,
    ];
}

/// Which part a key of [`Show::ui`] belongs to. Unknown keys are show data.
pub fn ui_key_part(key: &str) -> ShowPart {
    if key == "views" || key.starts_with("screen.") || key.starts_with("saved.") {
        // Saved window settings (`saved.window.<type>`) go with the windows.
        ShowPart::Views
    } else if key == "rights" {
        ShowPart::LocalSettings
    } else if key == "controllers" {
        // Surfaces (hardware drawings and touch surfaces) are the desk.
        ShowPart::Controllers
    } else {
        ShowPart::ShowData
    }
}

impl Show {
    /// A new show called `name` holding the `keep` parts of this one.
    pub fn new_keeping(&self, name: impl Into<String>, keep: &[ShowPart]) -> Show {
        let has = |p: ShowPart| keep.contains(&p);
        let mut new = if has(ShowPart::ShowData) {
            // Everything programmed, so the patch too (and the ui keys that
            // belong to show data); the other parts are filtered below.
            let mut s = self.clone();
            s.ui.retain(|k, _| ui_key_part(k) == ShowPart::ShowData);
            s.output = Default::default();
            s.input = Default::default();
            s
        } else {
            let mut s = Show::empty("");
            if has(ShowPart::Patch) {
                s.fixture_types = self.fixture_types.clone();
                s.fixtures = self.fixtures.clone();
                s.stage = self.stage.clone();
                // DMX curves are part of the patch in MA3.
                s.dmx_curves = self.dmx_curves.clone();
            }
            s
        };
        new.name = name.into();
        for (k, v) in &self.ui {
            let part = ui_key_part(k);
            if part != ShowPart::ShowData && has(part) {
                new.ui.insert(k.clone(), v.clone());
            }
        }
        if has(ShowPart::Controllers) {
            new.input = self.input.clone();
        }
        if has(ShowPart::DmxProtocols) {
            new.output = self.output.clone();
        }
        if !new.ui.contains_key("controllers") {
            crate::surface::add_default_surfaces(&mut new);
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::sample_show;
    use serde_json::json;

    fn show() -> Show {
        let mut s = sample_show();
        s.ui.insert("views".into(), json!([{"id": 1}]));
        s.ui.insert("screen.1".into(), json!({"grid": {}}));
        s.ui.insert(
            "saved.window.clock".into(),
            json!([{"name": "A", "settings": {}}]),
        );
        s.ui.insert("rights".into(), json!({"2": "playback"}));
        s.ui.insert("macros".into(), json!([1]));
        s.output.sacn_source_name = "Desk".into();
        s
    }

    #[test]
    fn keeps_nothing() {
        let n = show().new_keeping("Fresh", &[]);
        assert_eq!(n.name, "Fresh");
        assert!(n.fixtures.is_empty() && n.groups.is_empty());
        assert_eq!(
            n.ui.keys().collect::<Vec<_>>(),
            ["controllers"],
            "the default surfaces"
        );
        assert_eq!(n.output, Default::default());
        assert!(!n.shapes.is_empty(), "built-in shapes come with every show");
    }

    #[test]
    fn keeps_patch_and_views_only() {
        let old = show();
        let n = old.new_keeping("Tour", &[ShowPart::Patch, ShowPart::Views]);
        assert_eq!(n.fixtures, old.fixtures);
        assert_eq!(n.fixture_types, old.fixture_types);
        assert!(n.groups.is_empty() && n.sequences.is_empty() && n.presets.is_empty());
        assert_eq!(
            n.ui.keys().collect::<Vec<_>>(),
            ["controllers", "saved.window.clock", "screen.1", "views"]
        );
        assert_eq!(n.output, Default::default());
    }

    #[test]
    fn show_data_brings_the_patch_but_not_settings() {
        let old = show();
        let n = old.new_keeping("Copy", &[ShowPart::ShowData]);
        assert_eq!(n.fixtures, old.fixtures);
        assert_eq!(n.groups, old.groups);
        assert_eq!(n.sequences, old.sequences);
        assert_eq!(n.ui.keys().collect::<Vec<_>>(), ["controllers", "macros"]);
        assert_eq!(n.output, Default::default());
        let all = old.new_keeping("All", &ShowPart::ALL);
        assert_eq!(all.ui, old.ui);
        assert_eq!(all.output, old.output);
    }
}
