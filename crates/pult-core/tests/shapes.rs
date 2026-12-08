//! MA3 Shapes: a phaser linked to a shape takes Width / Transition /
//! Accel / Decel from it, unless set in the phaser; editing the shape
//! moves every linked phaser.

use pult_core::edit::{apply_all, Edit};
use pult_core::model::{Preset, StepField};
use pult_core::sample::sample_show;
use pult_core::shape::{builtin_shapes, link_shape, shape_from, unlink_shape};
use pult_core::*;

fn wave() -> Phaser {
    Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0)
}

#[test]
fn new_shows_and_old_files_get_the_builtin_shapes() {
    let show = sample_show();
    assert_eq!(show.shapes.len(), builtin_shapes().len());
    let mut j: serde_json::Value = serde_json::to_value(&show).unwrap();
    j.as_object_mut().unwrap().remove("shapes");
    let old: Show = serde_json::from_value(j).unwrap();
    assert_eq!(old.shapes.len(), 12);
}

#[test]
fn linking_takes_the_shape_and_own_values_win() {
    let show = sample_show();
    let snap = show.shape(5).unwrap(); // Snap: no transition
    let mut p = wave();
    p.steps[0].ease.insert(Attribute::Dimmer, [2.0, 2.0]);
    link_shape(&mut p, snap);
    assert_eq!(p.shape, Some(5));
    assert!(p.steps.iter().all(|s| s.transition == Some(0.0)));
    assert!(
        p.steps[0].ease.is_empty(),
        "calling a shape replaces hand-set curves"
    );
    // Set by hand: wins over the shape when it is applied again.
    p.steps[1].transition = Some(0.5);
    p.steps[1].own.insert(StepField::Transition);
    show.reshape(&mut p);
    assert_eq!(p.steps[1].transition, Some(0.5));
    assert_eq!(p.steps[0].transition, Some(0.0));
    unlink_shape(&mut p);
    assert_eq!(p.shape, None);
    assert_eq!(
        p.steps[0].transition,
        Some(0.0),
        "values stay after unlinking"
    );
}

#[test]
fn editing_a_shape_moves_linked_phasers_in_presets() {
    let mut show = sample_show();
    let mut p = wave();
    link_shape(&mut p, show.shape(2).unwrap());
    let pr = Preset {
        id: 900,
        name: "Wave".into(),
        kind: PresetKind::All,
        number: None,
        global: Default::default(),
        per_type: Default::default(),
        per_fixture: Default::default(),
        phaser: Some(Box::new(p)),
    };
    apply_all(&mut show, vec![Edit::PutPreset { preset: pr }]).unwrap();
    let mut sine = show.shape(2).unwrap().clone();
    sine.steps[0].accel = 0.0;
    sine.steps[1].width = 3.0;
    apply_all(&mut show, vec![Edit::PutShape { shape: sine }]).unwrap();
    let ph = show.preset(900).unwrap().phaser.as_ref().unwrap();
    assert_eq!(ph.steps[0].accel, 0.0);
    assert_eq!(ph.steps[1].width, Some(3.0));
    // Deleting the shape unlinks, values stay.
    apply_all(&mut show, vec![Edit::DeleteShape { id: 2 }]).unwrap();
    let ph = show.preset(900).unwrap().phaser.as_ref().unwrap();
    assert_eq!(ph.shape, None);
    assert_eq!(ph.steps[1].width, Some(3.0));
}

#[test]
fn a_shape_repeats_over_more_steps_and_can_be_stored_from_a_phaser() {
    let show = sample_show();
    let mut p = wave();
    p.steps.push(p.steps[0].clone());
    p.steps.push(p.steps[1].clone());
    link_shape(&mut p, show.shape(9).unwrap()); // Pulse: 0.4, 1.6 beats
    let w: Vec<f32> = (0..4).map(|i| p.step_width(i)).collect();
    assert_eq!(w, vec![0.4, 1.6, 0.4, 1.6]);
    let s = shape_from(&p, 20, "Mine");
    assert_eq!(s.steps.len(), 4);
    assert_eq!(s.steps[1].width, 1.6);
}

#[test]
fn programmer_phasers_follow_their_shape() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    let mut p = wave();
    p.shape = Some(5);
    st.apply_phaser(&show, p, 0.0).unwrap();
    let get = |st: &EngineState| match &st.programmer.lines.last().unwrap().content {
        LineContent::Phaser(p) => p.steps[0].transition,
        _ => None,
    };
    assert_eq!(
        get(&st),
        Some(0.0),
        "applied phaser takes its shape's values"
    );
    let mut snap = show.shape(5).unwrap().clone();
    snap.steps[0].transition = 0.25;
    apply_all(&mut show, vec![Edit::PutShape { shape: snap }]).unwrap();
    st.reshape(&show);
    assert_eq!(get(&st), Some(0.25));
}
