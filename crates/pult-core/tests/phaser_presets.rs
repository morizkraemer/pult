//! Phasers are preset content (MA3): built in the programmer, stored into a
//! preset or a cue. Old shows with a phaser pool are migrated on load.

use pult_core::attribute::PresetKind;
use pult_core::edit::PresetScope;
use pult_core::sample::{default_show, sample_show};
use pult_core::state::{store_cue, store_preset};
use pult_core::*;

fn dim(show: &Show, st: &EngineState, t: f64, f: u32) -> f32 {
    pult_core::render::resolve(show, st, t)
        .get(&fid(f))
        .and_then(|v| v.get(&Attribute::Dimmer))
        .copied()
        .unwrap_or(0.0)
}

#[test]
fn an_old_phaser_pool_becomes_presets() {
    let json = r#"{
        "format_version": 1, "name": "Old",
        "groups": [{"id": 1, "name": "G", "fixtures": []}],
        "phasers": [
            {"id": 4, "name": "Wave", "steps": [{"Dimmer": 1}, {"Dimmer": 0}], "bpm": 60},
            {"id": 5, "name": "Mix", "steps": [{"Dimmer": 1, "Pan": 0.2}, {"Dimmer": 0, "Pan": 0.8}], "bpm": 30}
        ],
        "sequences": [{"id": 1, "name": "S", "tracking": false, "wrap": true, "off_fade": 0,
            "auto_start": true, "auto_stop": true,
            "cues": [{"number": 1, "name": "", "fade": 0, "delay": 0, "trigger": {"kind": "go"},
                "lines": [{"target": {"group": 1}, "content": {"phaser": 5}}]}]}]
    }"#;
    let mut show: Show = serde_json::from_str(json).unwrap();
    let notes = show.sanitize();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(show.validate().is_empty(), "{:?}", show.validate());
    let wave = show
        .resolve_preset(&PresetRef::Address("1.1".into()))
        .unwrap();
    assert_eq!(wave.name, "Wave");
    assert_eq!(wave.phaser.as_ref().unwrap().bpm, 60.0);
    let mix = show
        .resolve_preset(&PresetRef::Address("21.1".into()))
        .unwrap();
    assert_eq!(mix.name, "Mix");
    let mix_id = mix.id;
    assert_eq!(
        show.sequences[0].cues[0].lines[0].content,
        LineContent::Preset(mix_id)
    );
    // Saved again, the pool is gone.
    let out = serde_json::to_value(&show).unwrap();
    assert!(out.get("phasers").is_none());
}

#[test]
fn the_default_show_has_its_phasers_in_the_dimmer_pool() {
    let show = default_show();
    let names: Vec<_> = show
        .phaser_presets()
        .iter()
        .map(|id| {
            let p = show.preset(*id).unwrap();
            (p.address(), p.name.clone())
        })
        .collect();
    assert_eq!(names.len(), 3);
    assert!(names.iter().all(|(a, _)| a.starts_with("1.")), "{names:?}");
    assert!(show.validate().is_empty(), "{:?}", show.validate());
}

#[test]
fn a_programmer_phaser_stores_into_a_preset_and_runs_from_it() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    let id = st
        .apply_phaser(
            &show,
            Phaser::wave(0, "Pulse", Attribute::Dimmer, 0.0, 1.0),
            0.0,
        )
        .unwrap();
    assert_eq!(id, 1);
    // Nothing went into the show yet: it lives in the programmer.
    assert_eq!(show.phaser_presets().len(), 2);
    let pid = store_preset(
        &mut show,
        &st,
        &PresetRef::Address("1.20".into()),
        None,
        None,
        Some(PresetScope::Universal),
        None,
    )
    .unwrap();
    let p = show.preset(pid).unwrap();
    assert_eq!(p.kind, PresetKind::Dimmer);
    assert_eq!(p.phaser.as_ref().unwrap().name, "Pulse");

    let mut play = EngineState::default();
    play.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    play.apply_preset(&show, pid).unwrap();
    assert_eq!(dim(&show, &play, 0.25, 1), dim(&show, &st, 0.25, 1));
}

#[test]
fn a_preset_pool_only_takes_its_own_attributes() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31]), SelectMode::Replace);
    st.apply_phaser(
        &show,
        Phaser::wave(0, "Sway", Attribute::Pan, 0.2, 0.8),
        0.0,
    )
    .unwrap();
    // A Pan phaser has nothing for the Color pool: nothing is stored…
    let r = store_preset(
        &mut show,
        &st,
        &PresetRef::Address("4.30".into()),
        None,
        None,
        Some(PresetScope::Universal),
        None,
    );
    assert!(r.is_err());
    assert!(show.preset_at(4, 30).is_none());
    // …and goes into Position.
    let r = store_preset(
        &mut show,
        &st,
        &PresetRef::Address("2.30".into()),
        None,
        None,
        Some(PresetScope::Universal),
        None,
    )
    .unwrap();
    assert!(show.preset(r).unwrap().phaser.is_some());
}

#[test]
fn a_programmer_phaser_stores_straight_into_a_cue() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.apply_phaser(
        &show,
        Phaser::wave(0, "Pulse", Attribute::Dimmer, 0.0, 1.0),
        0.0,
    )
    .unwrap();
    store_cue(
        &mut show,
        &st,
        50,
        Some(1.0),
        None,
        None,
        Default::default(),
        false,
        &[],
        Default::default(),
    )
    .unwrap();
    let l = &show.sequence(50).unwrap().cues[0].lines[0];
    assert!(matches!(&l.content, LineContent::Phaser(p) if p.name == "Pulse"));
    assert!(show.validate().is_empty(), "{:?}", show.validate());
    let mut play = EngineState::default();
    play.go(&show, 50, 0.0).unwrap();
    assert_eq!(dim(&show, &play, 0.25, 1), dim(&show, &st, 0.25, 1));
}

#[test]
fn editing_a_programmer_phaser_does_not_restart_or_end_it() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    let id = st
        .apply_phaser(
            &show,
            Phaser::wave(0, "Pulse", Attribute::Dimmer, 0.0, 1.0),
            0.0,
        )
        .unwrap();
    let before = st.running_phasers(&show, 1.0);
    let mut p = Phaser::wave(id, "Pulse", Attribute::Dimmer, 0.0, 1.0);
    p.bpm = 120.0;
    assert!(st.edit_programmer_phaser(p));
    st.end_phasers(&show, before, 1.0);
    assert!(st.ending_phasers.is_empty());
    assert_eq!(st.programmer.lines.len(), 1);
    assert!(!st.edit_programmer_phaser(Phaser::wave(77, "x", Attribute::Dimmer, 0.0, 1.0)));
}

#[test]
fn an_autosave_from_the_phaser_pool_days_keeps_its_programmer_phaser() {
    // Written by pultd before phasers became presets: Phaser 3 runs in the
    // programmer on Group 1, sequence 2 runs Phaser 1.
    let dir = std::env::temp_dir().join(format!("pult-legacy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/data/autosave-phaser-pool.json"
        ),
        dir.join("autosave.json"),
    )
    .unwrap();
    let store = pult_core::showfile::ShowStore::new(&dir);
    let a = store.read_autosave().unwrap().unwrap();
    let wings = a
        .show
        .presets
        .iter()
        .find(|p| p.name == "Wings wave")
        .expect("Phaser 3 became a preset");
    assert!(wings.phaser.is_some());
    let l = &a.state.programmer.lines[0];
    assert_eq!(l.content, LineContent::Preset(wings.id));
    std::fs::remove_dir_all(&dir).ok();
}
