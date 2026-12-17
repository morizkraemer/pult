//! MA3 programmer steps: a value in step 2 makes a phaser, steps hold
//! values per fixture (fans stay fans), the step swipey edits steps, and
//! the phaser layers act on the encoders.

use pult_core::model::StepField;
use pult_core::sample::sample_show;
use pult_core::steps::{PhaserLayer, StepEdit, StepMove};
use pult_core::*;

fn val(show: &Show, st: &EngineState, t: f64, f: u32, a: Attribute) -> f32 {
    pult_core::render::resolve(show, st, t)
        .get(&fid(f))
        .and_then(|v| v.get(&a))
        .copied()
        .unwrap_or(0.0)
}

fn setup(ids: &[u32]) -> (Show, EngineState) {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids(ids.iter().copied()), SelectMode::Replace);
    (show, st)
}

fn own(st: &EngineState) -> Vec<&Phaser> {
    st.programmer
        .lines
        .iter()
        .filter_map(|l| match &l.content {
            LineContent::Phaser(p) => Some(&**p),
            _ => None,
        })
        .collect()
}

fn step_val(p: &Phaser, k: usize, f: u32, a: &Attribute) -> Option<f32> {
    pult_core::phaser::step_value(
        p,
        &p.steps[k],
        a,
        false,
        Some(pult_core::phaser::UnitKey { id: fid(f), ty: "" }),
    )
}

#[test]
fn a_value_in_step_two_makes_a_phaser() {
    let (show, mut st) = setup(&[1, 2]);
    st.set_attribute(&show, Attribute::Dimmer, 0.0).unwrap();
    assert!(own(&st).is_empty(), "step 1 alone is a static value");
    assert_eq!(st.phaser_step_count(&show), 1);
    st.move_step(&show, StepMove::Next);
    assert_eq!(st.programmer.phaser_step, 1, "3 / 2: a new empty step");
    assert!(own(&st).is_empty(), "nothing changes before a value is set");
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    let ph = own(&st);
    assert_eq!(ph.len(), 1);
    let p = ph[0];
    assert_eq!(p.steps.len(), 2);
    assert_eq!(p.steps[0].values.get(&Attribute::Dimmer), Some(&0.0));
    assert_eq!(p.steps[1].values.get(&Attribute::Dimmer), Some(&1.0));
    assert!(
        p.steps.iter().all(|s| s.fixtures.is_empty()),
        "same on both: shared"
    );
    assert_eq!(p.timing, 2, "beats");
    assert_eq!((p.phase_from, p.phase_to), (0.0, 0.0), "MA3: all in phase");
    // The static value moved into step 1.
    assert!(st
        .programmer
        .values
        .get(&fid(1))
        .is_none_or(|v| !v.contains_key(&Attribute::Dimmer)));
    assert_eq!(st.phaser_step_count(&show), 2);
    // It moves: 60 BPM, a beat a step.
    let a = val(&show, &st, 0.0, 1, Attribute::Dimmer);
    let b = val(&show, &st, 1.0, 1, Attribute::Dimmer);
    assert!((a - b).abs() > 0.5, "{a} {b}");
}

#[test]
fn step_one_comes_from_the_stage_when_nothing_is_set() {
    let (show, mut st) = setup(&[31]);
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, Attribute::Pan, 0.8).unwrap();
    let p = own(&st)[0];
    let first = step_val(p, 0, 31, &Attribute::Pan).unwrap();
    let default = show.unit(fid(31)).unwrap().default(&Attribute::Pan);
    assert!(
        (first - default).abs() < 1e-6,
        "{first} vs default {default}"
    );
}

#[test]
fn a_fan_in_step_two_stays_a_fan() {
    let (show, mut st) = setup(&[11, 12, 13, 14]);
    st.set_attribute(&show, Attribute::ColorR, 0.0).unwrap();
    st.move_step(&show, StepMove::Next);
    st.fan_attribute(&show, Attribute::ColorR, 0.0, 1.0)
        .unwrap();
    let p = own(&st)[0];
    let got: Vec<f32> = [11, 12, 13, 14]
        .iter()
        .map(|f| step_val(p, 1, *f, &Attribute::ColorR).unwrap())
        .collect();
    assert!(
        (got[0] - 0.0).abs() < 1e-6 && (got[3] - 1.0).abs() < 1e-6,
        "{got:?}"
    );
    assert!(got[1] > got[0] && got[2] > got[1]);
    // Step 1 was the same everywhere: shared.
    assert_eq!(p.steps[0].values.get(&Attribute::ColorR), Some(&0.0));
}

#[test]
fn back_at_step_one_the_encoder_edits_step_one() {
    let (show, mut st) = setup(&[1, 2]);
    st.set_attribute(&show, Attribute::Dimmer, 0.0).unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    st.move_step(&show, StepMove::Prev);
    assert_eq!(st.programmer.phaser_step, 0);
    st.nudge_attribute(&show, Attribute::Dimmer, 0.25, &Default::default())
        .unwrap();
    let p = own(&st)[0];
    assert_eq!(p.steps.len(), 2);
    assert!((step_val(p, 0, 1, &Attribute::Dimmer).unwrap() - 0.25).abs() < 1e-6);
    assert!((step_val(p, 1, 1, &Attribute::Dimmer).unwrap() - 1.0).abs() < 1e-6);
    assert!(
        st.programmer.values.is_empty(),
        "no static value under the phaser"
    );
}

#[test]
fn nudge_in_a_step_starts_from_that_step() {
    let (show, mut st) = setup(&[1]);
    st.set_attribute(&show, Attribute::Dimmer, 0.2).unwrap();
    st.move_step(&show, StepMove::Next);
    // An empty new step starts from the step before it.
    st.nudge_attribute(&show, Attribute::Dimmer, 0.1, &Default::default())
        .unwrap();
    let p = own(&st)[0];
    assert!((step_val(p, 1, 1, &Attribute::Dimmer).unwrap() - 0.3).abs() < 1e-6);
}

#[test]
fn all_steps_writes_every_step() {
    let (show, mut st) = setup(&[1]);
    st.set_attribute(&show, Attribute::Dimmer, 0.0).unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, Attribute::Dimmer, 0.5).unwrap();
    st.move_step(&show, StepMove::All);
    st.nudge_attribute(&show, Attribute::Dimmer, -0.1, &Default::default())
        .unwrap();
    let p = own(&st)[0];
    let got: Vec<f32> = (0..3)
        .map(|k| step_val(p, k, 1, &Attribute::Dimmer).unwrap())
        .collect();
    for (g, w) in got.iter().zip([0.0, 0.9, 0.4]) {
        assert!((g - w).abs() < 1e-6, "{got:?}");
    }
}

#[test]
fn deleting_down_to_one_step_makes_it_static_again() {
    let (show, mut st) = setup(&[1, 2]);
    st.set_attribute(&show, Attribute::Dimmer, 0.3).unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    st.edit_steps(&show, StepEdit::Delete).unwrap();
    assert!(own(&st).is_empty());
    assert_eq!(st.programmer.phaser_step, 0);
    assert_eq!(
        st.programmer
            .values
            .get(&fid(1))
            .and_then(|v| v.get(&Attribute::Dimmer)),
        Some(&0.3)
    );
    for t in [0.0, 0.5, 1.3] {
        assert!((val(&show, &st, t, 2, Attribute::Dimmer) - 0.3).abs() < 1e-6);
    }
}

#[test]
fn the_step_swipey_inserts_copies_and_moves() {
    let (show, mut st) = setup(&[1]);
    st.set_attribute(&show, Attribute::Dimmer, 0.0).unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    // Copy step 2 → 3 steps, on the copy.
    st.edit_steps(&show, StepEdit::CopyNext).unwrap();
    assert_eq!(st.programmer.phaser_step, 2);
    st.set_attribute(&show, Attribute::Dimmer, 0.5).unwrap();
    // Move it left: 0, 0.5, 1.
    st.edit_steps(&show, StepEdit::MoveLeft).unwrap();
    assert_eq!(st.programmer.phaser_step, 1);
    let p = own(&st)[0];
    let got: Vec<f32> = (0..3)
        .map(|k| step_val(p, k, 1, &Attribute::Dimmer).unwrap())
        .collect();
    assert_eq!(got, vec![0.0, 0.5, 1.0]);
    // Insert before: an empty step that keeps the value before it.
    st.edit_steps(&show, StepEdit::InsertBefore).unwrap();
    let p = own(&st)[0];
    assert_eq!(p.steps.len(), 4);
    assert!(p.steps[1].values.is_empty());
    // Keep first: static again.
    st.edit_steps(&show, StepEdit::KeepFirst).unwrap();
    assert!(own(&st).is_empty());
    assert_eq!(st.phaser_step_count(&show), 1);
}

#[test]
fn a_preset_in_step_two_goes_into_the_step() {
    let (show, mut st) = setup(&[11, 12]);
    st.apply_preset(&show, 2).unwrap(); // Red, step 1, a preset line
    st.move_step(&show, StepMove::Next);
    st.apply_preset(&show, 3).unwrap(); // Blue in step 2
    let p = own(&st)[0];
    assert_eq!(p.steps.len(), 2);
    assert_eq!(p.steps[0].values.get(&Attribute::ColorR), Some(&1.0));
    assert_eq!(p.steps[1].values.get(&Attribute::ColorB), Some(&1.0));
    // The Red preset line handed its values to step 1.
    assert!(!st
        .programmer
        .lines
        .iter()
        .any(|l| matches!(l.content, LineContent::Preset(_))));
}

#[test]
fn hold_step_and_tap_presets_makes_one_step_each() {
    let (show, mut st) = setup(&[11, 12, 13, 14]);
    for p in [2, 3, 4] {
        st.apply_preset_stepped(&show, p, 0.0).unwrap();
    }
    let p = own(&st)[0];
    assert_eq!(p.steps.len(), 3);
    assert_eq!(p.steps[0].values.get(&Attribute::ColorG), Some(&0.0));
    assert_eq!(p.steps[1].values.get(&Attribute::ColorB), Some(&1.0));
    assert_eq!(p.steps[2].values.get(&Attribute::ColorG), Some(&1.0)); // White (RGB fixtures)
    assert_eq!(st.programmer.phaser_step, 2);
}

#[test]
fn a_static_preset_at_step_one_stomps() {
    let (show, mut st) = setup(&[31]);
    st.set_attribute(&show, Attribute::Pan, 0.1).unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, Attribute::Pan, 0.9).unwrap();
    st.move_step(&show, StepMove::First);
    st.apply_preset(&show, 5).unwrap(); // Center
    for t in [0.0, 0.5, 1.2] {
        assert!((val(&show, &st, t, 31, Attribute::Pan) - 0.5).abs() < 1e-6);
    }
}

#[test]
fn layers_edit_speed_width_and_ease() {
    let (show, mut st) = setup(&[1]);
    st.set_attribute(&show, Attribute::Dimmer, 0.0).unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    let d = Attribute::Dimmer;
    st.nudge_layer(&show, PhaserLayer::Speed, &d, 30.0).unwrap();
    st.nudge_layer(&show, PhaserLayer::Width, &d, 1.0).unwrap();
    st.nudge_layer(&show, PhaserLayer::Accel, &d, 0.5).unwrap();
    st.nudge_layer(&show, PhaserLayer::Transition, &d, -0.5)
        .unwrap();
    let p = own(&st)[0];
    assert_eq!(p.layers[&d].bpm, Some(90.0));
    assert_eq!(p.steps[1].width, Some(2.0), "per step: step 2 only");
    assert_eq!(p.steps[0].width, None);
    assert_eq!(p.steps[1].ease[&d], [0.5, 0.0]);
    assert!(p.steps[1].own.contains(&StepField::Accel));
    assert_eq!(p.steps[1].transition, Some(0.5));
    // The calculator sets a layer instead of adding to it.
    st.set_layer(&show, PhaserLayer::Speed, &d, 120.0).unwrap();
    st.set_layer(&show, PhaserLayer::Width, &d, 0.5).unwrap();
    st.set_layer(&show, PhaserLayer::Measure, &d, 3.1).unwrap();
    assert!(st.set_layer(&show, PhaserLayer::Phase, &d, 90.0).is_err());
    let p = own(&st)[0];
    assert_eq!(p.layers[&d].bpm, Some(120.0));
    assert_eq!(p.steps[1].width, Some(0.5));
    assert_eq!(p.measure, Some(3.125));
    // Phase fans out over the selection; a single fixture (or the Next
    // step) takes the whole turn (MA3: Next, Phase, Next, Phase).
    st.nudge_layer(&show, PhaserLayer::Phase, &d, 90.0).unwrap();
    let line = st
        .programmer
        .lines
        .iter()
        .find(|l| l.phaser(&show).is_some())
        .unwrap();
    assert_eq!(line.phase[&fid(1)], 90.0);
    // No phaser on Pan here.
    assert!(st
        .nudge_layer(&show, PhaserLayer::Speed, &Attribute::Pan, 1.0)
        .is_err());
}

#[test]
fn sync_off_starts_new_phasers_from_step_one() {
    let (show, mut st) = setup(&[1]);
    st.set_programmer_sync(false);
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    assert!(!own(&st)[0].sync);
    st.set_programmer_sync(true);
    assert!(own(&st)[0].sync);
}

#[test]
fn clear_goes_back_to_step_one() {
    let (show, mut st) = setup(&[1]);
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    st.clear_programmer(); // selection
    st.clear_programmer(); // active → inactive
    assert_eq!(st.programmer.phaser_step, 0);
    st.clear_programmer();
    assert!(own(&st).is_empty());
}

#[test]
fn a_relative_phaser_keeps_static_values_static() {
    let (show, mut st) = setup(&[31]);
    st.apply_phaser(&show, Phaser::circle(0, "", 0.1), 0.0)
        .unwrap();
    st.set_attribute(&show, Attribute::Pan, 0.4).unwrap();
    assert_eq!(
        st.programmer
            .values
            .get(&fid(31))
            .and_then(|v| v.get(&Attribute::Pan)),
        Some(&0.4)
    );
    assert_eq!(own(&st).len(), 1);
}

#[test]
fn stored_cue_plays_the_per_fixture_steps() {
    let (show, mut st) = setup(&[1, 2]);
    st.set_attribute(&show, Attribute::Dimmer, 0.0).unwrap();
    st.move_step(&show, StepMove::Next);
    st.fan_attribute(&show, Attribute::Dimmer, 0.5, 1.0)
        .unwrap();
    let lines = st.programmer_as_lines(&show);
    let p = lines.iter().find_map(|l| l.phaser(&show)).unwrap();
    // Step 2 holds 0.5 for fixture 1 and 1.0 for fixture 2.
    assert_eq!(step_val(p, 1, 1, &Attribute::Dimmer), Some(0.5));
    assert_eq!(step_val(p, 1, 2, &Attribute::Dimmer), Some(1.0));
    // Saved and loaded.
    let json = serde_json::to_string(p).unwrap();
    let back: Phaser = serde_json::from_str(&json).unwrap();
    assert_eq!(&back, p);
}

/// Moriz, 9 Dec: Dimmer 0, Next Step, Dimmer 50, then the Phase encoder
/// must turn the fixtures into a chase, not shift them all together
/// (which looked like a speed change).
#[test]
fn phase_encoder_makes_a_chase() {
    let (show, mut st) = setup(&[1, 2, 21, 22]);
    let d = Attribute::Dimmer;
    st.set_attribute(&show, d.clone(), 0.0).unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, d.clone(), 0.5).unwrap();
    let ids = [1, 2, 21, 22];
    let at = |st: &EngineState, t: f64| ids.map(|f| val(&show, st, t, f, d.clone()));
    let before = at(&st, 0.3);
    assert!(
        before.iter().all(|v| (v - before[0]).abs() < 1e-4),
        "in phase: {before:?}"
    );
    // Four encoder clicks of 90 = one full turn of 360.
    for _ in 0..4 {
        st.nudge_layer(&show, PhaserLayer::Phase, &d, 90.0).unwrap();
    }
    let line = st
        .programmer
        .lines
        .iter()
        .find(|l| l.phaser(&show).is_some())
        .unwrap();
    let ph: Vec<f32> = ids.iter().map(|f| line.phase[&fid(*f)]).collect();
    assert_eq!(
        ph,
        vec![0.0, 90.0, 180.0, 270.0],
        "k/n: the last never lands on the first"
    );
    let after = at(&st, 0.3);
    assert!(
        after.iter().any(|v| (v - after[0]).abs() > 0.1),
        "chase: fixtures differ at the same time {after:?}"
    );
    // Turning back closes the chase again.
    for _ in 0..4 {
        st.nudge_layer(&show, PhaserLayer::Phase, &d, -90.0)
            .unwrap();
    }
    let line = st
        .programmer
        .lines
        .iter()
        .find(|l| l.phaser(&show).is_some())
        .unwrap();
    assert!(ids.iter().all(|f| line.phase[&fid(*f)].abs() < 1e-3));
}

/// Moriz, 9 Dec: "when I clear everything, the lamps stay on". MA3's Clear
/// is three steps; the second leaves the chase running as inactive values.
#[test]
fn a_step_chaser_goes_out_on_the_third_clear() {
    let (show, mut st) = setup(&[1, 2]);
    let d = Attribute::Dimmer;
    st.set_attribute(&show, d.clone(), 0.0).unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, d.clone(), 1.0).unwrap();
    st.clear_programmer(); // selection
    st.clear_programmer(); // active -> inactive, still on stage
    assert!(!st.programmer.inactive_lines.is_empty());
    assert!((0..8).any(|i| val(&show, &st, i as f64 * 0.25, 1, d.clone()) > 0.1));
    st.clear_programmer(); // all
    assert!((0..8).all(|i| val(&show, &st, i as f64 * 0.25, 1, d.clone()) == 0.0));
}

/// Moriz, 15 Dec: a Tilt Form (relative phaser) and a Dimmer step on the
/// same fixtures made two phasers, so the editor showed one at a time.
/// MA3 has one phaser in the programmer: the dimmer joins it, the
/// position motion stays the same (now its relative layer).
#[test]
fn a_dimmer_step_joins_a_relative_position_phaser() {
    let (show, mut st) = setup(&[31]);
    st.apply_phaser(&show, Phaser::circle(0, "", 0.1), 0.0)
        .unwrap();
    let before: Vec<f32> = (0..8)
        .map(|k| val(&show, &st, k as f64 * 0.37, 31, Attribute::Pan))
        .collect();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    let ph = own(&st);
    assert_eq!(ph.len(), 1, "one phaser");
    let p = ph[0];
    assert_eq!(p.mode, PhaserMode::Absolute);
    let attrs = pult_core::phaser::attributes(p);
    assert!(attrs.contains(&Attribute::Pan) && attrs.contains(&Attribute::Dimmer));
    assert!(p
        .steps
        .iter()
        .all(|s| !s.values.contains_key(&Attribute::Pan)));
    let after: Vec<f32> = (0..8)
        .map(|k| val(&show, &st, k as f64 * 0.37, 31, Attribute::Pan))
        .collect();
    for (a, b) in before.iter().zip(&after) {
        assert!((a - b).abs() < 1e-4, "{before:?} {after:?}");
    }
}
