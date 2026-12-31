//! MA3 Shapes: a phaser linked to a shape takes Width / Transition /
//! Accel / Decel from it, unless set in the phaser; editing the shape
//! moves every linked phaser.

use pult_core::edit::{apply_all, Edit, Pool};
use pult_core::model::{Preset, StepField};
use pult_core::sample::sample_show;
use pult_core::shape::{builtin_shapes, link_shape, shape_from, unlink_shape};
use pult_core::*;

fn wave() -> Phaser {
    Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0)
}

fn unlock(show: &mut Show, id: u32) {
    apply_all(
        show,
        vec![Edit::Lock {
            pool: Pool::Shape,
            id,
            lock: false,
        }],
    )
    .unwrap();
}

#[test]
fn new_shows_and_old_files_get_the_builtin_shapes() {
    let show = sample_show();
    assert_eq!(show.shapes.len(), builtin_shapes().len());
    let mut j: serde_json::Value = serde_json::to_value(&show).unwrap();
    j.as_object_mut().unwrap().remove("shapes");
    let old: Show = serde_json::from_value(j).unwrap();
    assert_eq!(old.shapes.len(), 15);
    assert!(old.shapes.iter().all(|s| s.lock));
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
    let pr = Preset::with_phaser(900, "Wave", PresetKind::All, p);
    apply_all(&mut show, vec![Edit::PutPreset { preset: pr }]).unwrap();
    unlock(&mut show, 2);
    let mut sine = show.shape(2).unwrap().clone();
    sine.steps[0].accel = 0.0;
    sine.steps[1].width = 3.0;
    apply_all(&mut show, vec![Edit::PutShape { shape: sine }]).unwrap();
    let ph = show.preset(900).unwrap().phaser().unwrap();
    assert_eq!(ph.steps[0].accel, 0.0);
    assert_eq!(ph.steps[1].width, Some(0.75)); // 3 of 4 parts of the beat
                                               // Deleting the shape unlinks, values stay.
    apply_all(&mut show, vec![Edit::DeleteShape { id: 2 }]).unwrap();
    let ph = show.preset(900).unwrap().phaser().unwrap();
    assert_eq!(ph.shape, None);
    assert_eq!(ph.steps[1].width, Some(0.75)); // 3 of 4 parts of the beat
}

#[test]
fn a_shape_repeats_over_more_steps_and_can_be_stored_from_a_phaser() {
    let show = sample_show();
    let mut p = wave();
    p.steps.push(p.steps[0].clone());
    p.steps.push(p.steps[1].clone());
    link_shape(&mut p, show.shape(9).unwrap()); // Pulse: 0.4, 1.6 beats
    let w: Vec<f32> = (0..4).map(|i| p.step_width(i)).collect();
    // They share out the wave's one-beat Measure.
    assert_eq!(w, vec![0.1, 0.4, 0.1, 0.4]);
    let s = shape_from(&p, 20, "Mine");
    assert_eq!(s.steps.len(), 4);
    assert_eq!(s.steps[1].width, 0.4);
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
    unlock(&mut show, 5);
    let mut snap = show.shape(5).unwrap().clone();
    snap.steps[0].transition = 0.25;
    apply_all(&mut show, vec![Edit::PutShape { shape: snap }]).unwrap();
    st.reshape(&show);
    assert_eq!(get(&st), Some(0.25));
}

/// Radius range (min, max) of a relative Pan/Tilt phaser over one cycle.
fn radius_range(p: &Phaser) -> (f32, f32) {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for k in 0..400 {
        let x = k as f32 / 400.0;
        let dp = pult_core::phaser::value(p, &Attribute::Pan, x).unwrap();
        let dt = pult_core::phaser::value(p, &Attribute::Tilt, x).unwrap();
        let d = (dp * dp + dt * dt).sqrt();
        lo = lo.min(d);
        hi = hi.max(d);
    }
    (lo, hi)
}

#[test]
fn circle_shape_keeps_a_circle_round() {
    // Calling Circle clears hand-set curves; one Accel/Decel per step
    // on both axes drew a diamond (radius dipping to 71 %).
    let show = sample_show();
    let circle = show.shapes.iter().find(|s| s.name == "Circle").unwrap();
    let mut p = Phaser::circle(0, "", 0.1);
    link_shape(&mut p, circle);
    let (lo, hi) = radius_range(&p);
    assert!(lo > 0.097 && hi < 0.103, "radius {lo}..{hi}");
}

/// A show as main saved it before Forms joined the pool.
fn old_show() -> Show {
    let mut show = sample_show();
    show.shape_set = 0;
    show.shapes.truncate(12);
    for s in &mut show.shapes {
        s.lock = false;
        s.steps.iter_mut().for_each(|x| x.values.clear());
    }
    show.shapes[11].name = "Circle P/T".into();
    show
}

#[test]
fn old_shows_get_the_new_standard_shapes_once() {
    let mut show = old_show();
    show.sanitize();
    assert_eq!(show.shapes, builtin_shapes());

    // Changed and deleted shapes stay as they are; a taken number is left alone.
    let mut show = old_show();
    show.shapes[4].steps[0].transition = 0.3;
    show.shapes.remove(0);
    let mut mine = show.shapes[0].clone();
    (mine.id, mine.name) = (13, "Mine".into());
    show.shapes.push(mine);
    show.sanitize();
    assert!(show.shape(1).is_none());
    let snap = show.shape(5).unwrap();
    assert!(!snap.lock && snap.steps[0].transition == 0.3);
    assert_eq!(show.shape(13).unwrap().name, "Mine");
    let names =
        |show: &Show| -> Vec<String> { show.shapes.iter().map(|s| s.name.clone()).collect() };
    let n = names(&show);
    for want in ["Circle", "Figure 8", "Rectangle", "Random"] {
        assert_eq!(n.iter().filter(|x| *x == want).count(), 1, "{want}");
    }
    // Only once: a new shape deleted later does not come back.
    let id = show.shapes.iter().find(|s| s.name == "Random").unwrap().id;
    apply_all(
        &mut show,
        vec![
            Edit::Lock {
                pool: Pool::Shape,
                id,
                lock: false,
            },
            Edit::DeleteShape { id },
        ],
    )
    .unwrap();
    assert!(!names(&show).contains(&"Random".to_string()));
}

#[test]
fn locked_shapes_refuse_changes_until_unlocked() {
    use pult_core::edit::{CopyMode, Pool};
    let mut show = sample_show();
    let mut sine = show.shape(2).unwrap().clone();
    sine.steps[0].accel = 0.5;
    let pool = Pool::Shape;
    for e in [
        Edit::PutShape {
            shape: sine.clone(),
        },
        Edit::DeleteShape { id: 2 },
        Edit::Rename {
            pool,
            id: 2,
            name: "x".into(),
        },
        Edit::MovePoolItem {
            pool,
            from: 2,
            to: 30,
        },
        Edit::CopyPoolItem {
            pool,
            from: 1,
            to: 2,
            mode: CopyMode::Overwrite,
        },
    ] {
        let err = apply_all(&mut show, vec![e]).unwrap_err().to_string();
        assert!(err.contains("Shape 2 is locked"), "{err}");
    }
    // A copy starts unlocked.
    let copy = Edit::CopyPoolItem {
        pool,
        from: 2,
        to: 30,
        mode: CopyMode::Empty,
    };
    apply_all(&mut show, vec![copy, Edit::DeleteShape { id: 30 }]).unwrap();
    apply_all(
        &mut show,
        vec![
            Edit::Lock {
                pool: Pool::Shape,
                id: 2,
                lock: false,
            },
            Edit::PutShape { shape: sine },
        ],
    )
    .unwrap();
    assert_eq!(show.shape(2).unwrap().steps[0].accel, 0.5);
}
