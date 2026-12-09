//! MA3 Free splines (handles that bend an axis that doesn't change),
//! NShot / Stay and Direction.
#![allow(clippy::field_reassign_with_default)]

use pult_core::model::{PhaserDirection, PhaserStep};
use pult_core::phaser::{layer_value, place};
use pult_core::sample::sample_show;
use pult_core::*;

fn step(pan: f32, tilt: f32) -> PhaserStep {
    PhaserStep::new(
        [(Attribute::Pan, pan), (Attribute::Tilt, tilt)]
            .into_iter()
            .collect(),
    )
}

#[test]
fn free_handles_make_a_circle_from_two_stacked_points() {
    // MA3's manual circle: two points straight above each other, then a
    // handle dragged sideways. Pan never changes between the steps.
    let mut p = Phaser {
        steps: vec![step(0.5, 0.4), step(0.5, 0.6)],
        ..Phaser::default()
    };
    let k = 0.4 / 3.0;
    p.steps[0].free.insert(Attribute::Pan, [k, -k]);
    p.steps[1].free.insert(Attribute::Pan, [-k, k]);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for i in 0..200 {
        let x = i as f32 / 200.0;
        let dp = layer_value(&p, &Attribute::Pan, x, false).unwrap() - 0.5;
        let dt = layer_value(&p, &Attribute::Tilt, x, false).unwrap() - 0.5;
        let d = (dp * dp + dt * dt).sqrt();
        lo = lo.min(d);
        hi = hi.max(d);
    }
    assert!(lo > 0.085 && hi < 0.115, "radius {lo}..{hi}");
    // Halfway out it is right of the line, halfway back left of it.
    assert!(layer_value(&p, &Attribute::Pan, 0.25, false).unwrap() > 0.59);
    assert!(layer_value(&p, &Attribute::Pan, 0.75, false).unwrap() < 0.41);
}

#[test]
fn free_handles_of_the_relative_layer_are_their_own() {
    let mut p = Phaser {
        steps: vec![step(0.5, 0.4), step(0.5, 0.6)],
        ..Phaser::default()
    };
    for s in &mut p.steps {
        s.relative.insert(Attribute::Pan, 0.0);
    }
    p.steps[0].free_rel.insert(Attribute::Pan, [0.1, 0.0]);
    // Absolute Pan stays put, the relative layer bends.
    assert!((layer_value(&p, &Attribute::Pan, 0.25, false).unwrap() - 0.5).abs() < 1e-6);
    assert!(layer_value(&p, &Attribute::Pan, 0.25, true).unwrap() > 0.03);
}

#[test]
fn proportional_ease_is_unchanged() {
    let p = Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0);
    let v = layer_value(&p, &Attribute::Dimmer, 0.25, false).unwrap();
    assert!((v - 0.5).abs() < 1e-4);
}

fn dimmer(show: &Show, st: &EngineState, t: f64) -> f32 {
    pult_core::render::resolve(show, st, t)
        .get(&fid(1))
        .and_then(|v| v.get(&Attribute::Dimmer))
        .copied()
        .unwrap_or(0.0)
}

#[test]
fn nshot_runs_n_cycles_then_lets_go_or_stays() {
    let show = sample_show();
    for stay in [false, true] {
        let mut st = EngineState::default();
        st.select_fixtures(&show, fids([1]), SelectMode::Replace);
        // 0.2 → 1.0, one cycle a second; half a shot ends on step 2.
        let mut p = Phaser::wave(0, "", Attribute::Dimmer, 0.2, 1.0);
        p.nshot = Some(0.5);
        p.stay = stay;
        st.apply_phaser(&show, p, 0.0).unwrap();
        assert!((dimmer(&show, &st, 0.25) - 0.6).abs() < 0.01);
        let after = dimmer(&show, &st, 3.0);
        if stay {
            assert!((after - 1.0).abs() < 0.01, "stay holds step 2: {after}");
        } else {
            assert!(after < 0.01, "lets go: {after}");
        }
    }
}

#[test]
fn backward_and_alternate() {
    let mut p = Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0);
    p.direction = PhaserDirection::Backward;
    assert!((place(&p, 0.25, 0.0, None).unwrap() - 0.75).abs() < 1e-6);

    // A 3-step chase alternates 1-2-3-2-1, each step the same time.
    let mut c = Phaser::default();
    c.steps = [0.0, 0.5, 1.0]
        .iter()
        .map(|v| PhaserStep::new([(Attribute::Dimmer, *v)].into_iter().collect()))
        .collect();
    c.transition = 0.0;
    c.direction = PhaserDirection::Alternate;
    let at = |cy: f64| {
        let x = place(&c, cy, 0.0, None).unwrap();
        layer_value(&c, &Attribute::Dimmer, x, false).unwrap()
    };
    let seq: Vec<f32> = [0.05, 0.25, 0.45, 0.55, 0.75, 0.95]
        .iter()
        .map(|&x| at(x))
        .collect();
    assert_eq!(seq, vec![0.0, 0.5, 1.0, 1.0, 0.5, 0.0]);
}

#[test]
fn new_fields_round_trip_and_old_files_load() {
    let mut p = Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0);
    p.nshot = Some(2.0);
    p.stay = true;
    p.direction = PhaserDirection::Alternate;
    p.steps[0].free.insert(Attribute::Dimmer, [0.1, 0.2]);
    let j = serde_json::to_string(&p).unwrap();
    let q: Phaser = serde_json::from_str(&j).unwrap();
    assert_eq!(q.nshot, Some(2.0));
    assert!(q.stay);
    assert_eq!(q.direction, PhaserDirection::Alternate);
    assert_eq!(q.steps[0].free.get(&Attribute::Dimmer), Some(&[0.1, 0.2]));
    let plain = serde_json::to_string(&Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0)).unwrap();
    assert!(!plain.contains("nshot") && !plain.contains("direction") && !plain.contains("free"));
}
