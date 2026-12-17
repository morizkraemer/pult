//! Presets hold their values in steps, like MA3: one step is a static
//! preset, more make a phaser. A value set in one step only is fixed; set
//! in more steps, it moves. A value is never both, so a preset can't hide a
//! fixed value under its phaser.

use pult_core::edit::{PresetScope, StoreMode};
use pult_core::sample::sample_show;
use pult_core::state::store_preset;
use pult_core::*;

fn addr(s: &str) -> PresetRef {
    PresetRef::Address(s.into())
}

fn dimmer(show: &Show, st: &EngineState, t: f64, f: u32) -> f32 {
    render::resolve(show, st, t)
        .get(&fid(f))
        .and_then(|v| v.get(&Attribute::Dimmer))
        .copied()
        .unwrap_or(0.0)
}

#[test]
fn an_old_preset_moves_its_static_values_into_step_one() {
    // Old format: static values beside a phaser. Tilt sits under a relative
    // Tilt phaser (its base, kept); Dimmer sat under an absolute Dimmer
    // phaser (never visible, dropped); Zoom has no phaser (kept).
    let json = r#"{
        "id": 1, "name": "Old", "kind": "all",
        "global": {"Tilt": 0.5, "Dimmer": 0.3, "Zoom": 0.7},
        "phaser": {"mode": "relative", "bpm": 60, "timing": 2,
            "steps": [{"values": {"Tilt": -0.1}}, {"values": {"Tilt": 0.1}}]}
    }"#;
    let p: Preset = serde_json::from_str(json).unwrap();
    assert_eq!(
        p.content.mode,
        PhaserMode::Absolute,
        "offsets go to the relative layer"
    );
    assert_eq!(p.content.steps[0].values[&Attribute::Tilt], 0.5);
    assert_eq!(p.content.steps[0].relative[&Attribute::Tilt], -0.1);
    assert_eq!(p.content.steps[1].relative[&Attribute::Tilt], 0.1);
    assert_eq!(p.shared_values()[&Attribute::Zoom], 0.7);

    let json = r#"{
        "id": 2, "name": "Hidden", "kind": "dimmer",
        "global": {"Dimmer": 0.3},
        "phaser": {"bpm": 60, "timing": 2,
            "steps": [{"values": {"Dimmer": 1}}, {"values": {"Dimmer": 0}}]}
    }"#;
    let p: Preset = serde_json::from_str(json).unwrap();
    assert!(p.shared_values().is_empty(), "the covered 0.3 is gone");
    assert_eq!(p.content.steps[0].values[&Attribute::Dimmer], 1.0);

    // Saved and read again: the same preset, in the new form only.
    let out = serde_json::to_value(&p).unwrap();
    assert!(out.get("global").is_none() && out.get("phaser").is_none());
    let back: Preset = serde_json::from_value(out).unwrap();
    assert_eq!(back, p);
}

#[test]
fn a_static_preset_is_one_step() {
    let show = sample_show();
    let full = show.resolve_preset(&addr("1.1")).unwrap();
    assert_eq!(full.content.steps.len(), 1);
    assert!(full.phaser().is_none());
    assert_eq!(full.shared_values()[&Attribute::Dimmer], 1.0);
    let wave = show.resolve_preset(&addr("1.2")).unwrap();
    assert!(wave.phaser().is_some());
}

/// The gap the old model had: Store a phaser into a preset that already
/// held a static value on the same attribute. The old value used to stay,
/// covered by the phaser.
#[test]
fn storing_a_phaser_over_a_static_value_replaces_it() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([21, 22]), SelectMode::Replace);
    st.set_attribute(&show, Attribute::Dimmer, 0.3).unwrap();
    st.set_attribute(&show, Attribute::ColorR, 1.0).unwrap();
    store_preset(
        &mut show,
        &st,
        &addr("21.40"),
        None,
        None,
        Some(PresetScope::Universal),
        None,
    )
    .unwrap();

    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([21, 22]), SelectMode::Replace);
    st.apply_phaser(
        &show,
        Phaser::wave(0, "Pulse", Attribute::Dimmer, 0.0, 1.0),
        0.0,
    )
    .unwrap();
    store_preset(&mut show, &st, &addr("21.40"), None, None, None, None).unwrap();

    let p = show.resolve_preset(&addr("21.40")).unwrap();
    assert!(p.phaser().is_some());
    let fixed = p.shared_values();
    assert!(
        !fixed.contains_key(&Attribute::Dimmer),
        "no hidden dimmer: {fixed:?}"
    );
    assert_eq!(
        fixed[&Attribute::ColorR],
        1.0,
        "colour is not covered, it stays"
    );
    // Every Dimmer value in the preset is a phaser step.
    let dimmer_steps = p
        .content
        .steps
        .iter()
        .filter(|s| s.values.contains_key(&Attribute::Dimmer))
        .count();
    assert_eq!(dimmer_steps, 2);
}

#[test]
fn a_fixed_value_cannot_go_under_a_moving_one() {
    let show = sample_show();
    let mut p = show.resolve_preset(&addr("1.2")).unwrap().clone();
    assert!(!p.put_fixed(&Level::Shared, &Attribute::Dimmer, 0.5));
    assert!(p.put_fixed(&Level::Shared, &Attribute::Zoom, 0.5));
    assert_eq!(p.content.steps[0].values[&Attribute::Zoom], 0.5);
    assert!(p.phaser().is_some());
}

#[test]
fn store_remove_with_a_phaser_keeps_the_fixed_values() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([21, 22]), SelectMode::Replace);
    st.set_attribute(&show, Attribute::ColorR, 1.0).unwrap();
    st.apply_phaser(
        &show,
        Phaser::wave(0, "Pulse", Attribute::Dimmer, 0.0, 1.0),
        0.0,
    )
    .unwrap();
    store_preset(
        &mut show,
        &st,
        &addr("21.41"),
        None,
        None,
        Some(PresetScope::Universal),
        None,
    )
    .unwrap();
    assert!(show
        .resolve_preset(&addr("21.41"))
        .unwrap()
        .phaser()
        .is_some());

    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([21, 22]), SelectMode::Replace);
    st.apply_phaser(
        &show,
        Phaser::wave(0, "Pulse", Attribute::Dimmer, 0.0, 1.0),
        0.0,
    )
    .unwrap();
    store_preset(
        &mut show,
        &st,
        &addr("21.41"),
        None,
        None,
        None,
        Some(StoreMode::Remove),
    )
    .unwrap();
    let p = show.resolve_preset(&addr("21.41")).unwrap();
    assert!(p.phaser().is_none());
    assert_eq!(p.content.steps.len(), 1);
    assert_eq!(p.shared_values()[&Attribute::ColorR], 1.0);
}

/// MA3: a value in one step of a phaser stays put; the phaser runs the
/// rest. Pult plays it as a static value under the phaser.
#[test]
fn a_value_in_one_step_of_a_phaser_is_fixed() {
    let mut show = sample_show();
    let mut ph = Phaser::wave(0, "Pulse", Attribute::Dimmer, 0.0, 1.0);
    ph.steps[0].values.insert(Attribute::Zoom, 0.4);
    assert!(phaser::moves_absolute(&ph, &Attribute::Dimmer));
    assert!(!phaser::moves_absolute(&ph, &Attribute::Zoom));
    assert_eq!(phaser::moving(&ph), vec![Attribute::Dimmer]);
    show.presets
        .push(Preset::with_phaser(99, "P", PresetKind::All, ph));

    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.apply_preset(&show, 99).unwrap();
    // The dimmer moves, half a cycle apart for the two fixtures.
    let a = dimmer(&show, &st, 0.1, 1);
    let b = dimmer(&show, &st, 0.1, 2);
    assert!((a - b).abs() > 0.1, "{a} {b}");
    let line = &st.programmer.lines[0];
    let fixed = render::line_values(&show, line);
    assert!(
        fixed.iter().all(|(_, a, _)| *a == Attribute::Zoom),
        "{fixed:?}"
    );
}

#[test]
fn an_old_static_value_stays_where_the_phaser_gives_none() {
    // Pan moves on fixture 1 only: fixture 2 kept showing the static Pan.
    let json = r#"{
        "id": 3, "name": "Part", "kind": "all",
        "global": {"Pan": 0.5},
        "phaser": {"bpm": 60, "timing": 2, "steps": [
            {"values": {}, "fixtures": {"1": {"Pan": 0.2}}},
            {"values": {}, "fixtures": {"1": {"Pan": 0.8}}}]}
    }"#;
    let p: Preset = serde_json::from_str(json).unwrap();
    assert_eq!(p.content.steps[0].values[&Attribute::Pan], 0.5);
    assert_eq!(p.content.steps[0].fixtures[&fid(1)][&Attribute::Pan], 0.2);
}

#[test]
fn an_old_static_dimmer_beside_a_phaser_with_a_rest_stays_on() {
    // Tilt runs 2 beats in a 4-beat Measure: the rest must not turn the
    // static Dimmer off.
    let json = r#"{
        "id": 4, "name": "Rest", "kind": "all",
        "global": {"Dimmer": 1},
        "phaser": {"bpm": 60, "timing": 2, "measure": 4, "steps": [
            {"values": {"Tilt": 0.2}}, {"values": {"Tilt": 0.8}}]}
    }"#;
    let p: Preset = serde_json::from_str(json).unwrap();
    assert!(!phaser::moves_absolute(&p.content, &Attribute::Dimmer));
    assert!(phaser::moves_absolute(&p.content, &Attribute::Tilt));
    let mut show = sample_show();
    let mut p = p;
    p.id = 900;
    show.presets.push(p);
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([21]), SelectMode::Replace);
    st.apply_preset(&show, 900).unwrap();
    for t in [0.1, 1.5, 2.5, 3.5] {
        assert_eq!(dimmer(&show, &st, t, 21), 1.0, "at {t} s");
    }
}
