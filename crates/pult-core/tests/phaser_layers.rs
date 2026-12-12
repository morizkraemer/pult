//! MA3 phaser model: real circles (per-attribute Accel/Decel), Width in
//! beats with Measure, absolute + relative layers in one step, speed and
//! phase per attribute, Sync, per-fixture phase, static values stomping.

use pult_core::model::AttrLayer;
use pult_core::sample::sample_show;
use pult_core::state::PhaseOp;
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

#[test]
fn circle_keeps_its_radius() {
    let (show, mut st) = setup(&[31]);
    st.set_attribute(&show, Attribute::Pan, 0.5).unwrap();
    st.set_attribute(&show, Attribute::Tilt, 0.5).unwrap();
    let r = 0.1;
    st.apply_phaser(&show, Phaser::circle(0, "", r), 0.0)
        .unwrap();
    // 20 BPM, 4 beats a cycle = 12 s.
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for k in 0..240 {
        let t = k as f64 * 0.05;
        let dp = val(&show, &st, t, 31, Attribute::Pan) - 0.5;
        let dt = val(&show, &st, t, 31, Attribute::Tilt) - 0.5;
        let d = (dp * dp + dt * dt).sqrt();
        lo = lo.min(d);
        hi = hi.max(d);
    }
    assert!(lo > r * 0.97 && hi < r * 1.03, "radius {lo}..{hi}");
}

#[test]
fn position_phaser_is_relative_at_20_bpm() {
    let p = Phaser::circle(0, "", 0.1);
    assert_eq!(p.mode, PhaserMode::Relative);
    assert_eq!(p.bpm, 20.0);
    assert!((pult_core::phaser::rate(&p, 1.0) - 20.0 / 60.0 / 4.0).abs() < 1e-9);
}

#[test]
fn width_is_beats_and_measure_sets_the_cycle() {
    let mut p = Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0);
    p.measure = None;
    p.width = 1.0;
    p.steps[0].width = Some(2.0); // 200 % = two beats
    assert_eq!(p.cycle_beats(), 3.0);
    let (s, d) = pult_core::phaser::timeline(&p);
    assert!((s[1] - 2.0 / 3.0).abs() < 1e-6 && (d[1] - 1.0 / 3.0).abs() < 1e-6);
    p.measure = Some(4.0);
    assert_eq!(p.cycle_beats(), 4.0);
    // A rest after the last step: intensity is off there.
    assert_eq!(
        pult_core::phaser::value(&p, &Attribute::Dimmer, 0.9),
        Some(0.0)
    );
}

#[test]
fn old_timing_loads_with_the_same_look() {
    // Old file: lengths are shares of the cycle, width a fraction.
    let json = r#"{"id":1,"name":"old","steps":[{"values":{"Dimmer":0},"length":1},{"values":{"Dimmer":1},"length":3}],"bpm":60,"width":1}"#;
    let p: Phaser = serde_json::from_str(json).unwrap();
    assert_eq!(p.timing, 2);
    let (s, _) = pult_core::phaser::timeline(&p);
    assert!((s[1] - 0.25).abs() < 1e-6, "{s:?}");
    // One cycle a beat, as before.
    assert!((pult_core::phaser::rate(&p, 1.0) - 1.0).abs() < 1e-6);
}

#[test]
fn absolute_and_relative_in_one_step() {
    let (show, mut st) = setup(&[31]);
    st.set_attribute(&show, Attribute::Tilt, 0.5).unwrap();
    let mut p = Phaser::wave(0, "", Attribute::Pan, 0.2, 0.2);
    p.transition = 0.0;
    p.steps[0].relative.insert(Attribute::Tilt, 0.1);
    p.steps[1].relative.insert(Attribute::Tilt, -0.1);
    st.apply_phaser(&show, p, 0.0).unwrap();
    // Wave: one cycle a beat, step 1 in the first half.
    assert!((val(&show, &st, 0.1, 31, Attribute::Pan) - 0.2).abs() < 1e-4);
    assert!((val(&show, &st, 0.1, 31, Attribute::Tilt) - 0.6).abs() < 1e-4);
    assert!((val(&show, &st, 0.6, 31, Attribute::Tilt) - 0.4).abs() < 1e-4);
}

#[test]
fn an_attribute_can_have_its_own_speed_and_phase() {
    let mut p = Phaser::wave(0, "", Attribute::Pan, 0.0, 1.0);
    for (i, s) in p.steps.iter_mut().enumerate() {
        s.values.insert(Attribute::Tilt, i as f32);
    }
    p.layers.insert(
        Attribute::Tilt,
        AttrLayer {
            bpm: Some(120.0),
            ..Default::default()
        },
    );
    assert!((pult_core::phaser::attr_rate(&p, &Attribute::Tilt, 1.0) - 2.0).abs() < 1e-6);
    assert!((pult_core::phaser::attr_rate(&p, &Attribute::Pan, 1.0) - 1.0).abs() < 1e-6);
    p.layers.get_mut(&Attribute::Tilt).unwrap().phase_from = Some(180.0);
    p.layers.get_mut(&Attribute::Tilt).unwrap().phase_to = Some(180.0);
    let (show, mut st) = setup(&[31]);
    p.transition = 0.0;
    p.layers.get_mut(&Attribute::Tilt).unwrap().bpm = None;
    st.apply_phaser(&show, p, 0.0).unwrap();
    // Half a cycle apart: Pan in step 1 while Tilt is in step 2.
    assert!(val(&show, &st, 0.1, 31, Attribute::Pan) < 0.01);
    assert!(val(&show, &st, 0.1, 31, Attribute::Tilt) > 0.99);
}

#[test]
fn sync_off_starts_at_step_1_when_applied() {
    let (show, mut st) = setup(&[31]);
    let mut p = Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0);
    p.transition = 0.0;
    p.sync = false;
    st.apply_phaser(&show, p, 10.6).unwrap();
    assert!(val(&show, &st, 10.7, 31, Attribute::Dimmer) < 0.01);
}

#[test]
fn per_fixture_phase_360_reset_invert() {
    let (show, mut st) = setup(&[1, 2, 21, 22]);
    let mut p = Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0);
    p.transition = 0.0;
    st.apply_phaser(&show, p, 0.0).unwrap();
    let n = st.phaser_phase(&show, PhaseOp::Even, None).unwrap();
    assert_eq!(n, 4);
    let line = st
        .programmer
        .lines
        .iter()
        .find(|l| l.phaser(&show).is_some())
        .unwrap();
    let ph: Vec<f32> = [1, 2, 21, 22]
        .iter()
        .map(|f| line.phase[&fid(*f)])
        .collect();
    assert_eq!(ph, vec![0.0, 90.0, 180.0, 270.0]);
    // 31 at 0°, 33 at 180°: opposite halves of the wave.
    assert!(val(&show, &st, 0.1, 1, Attribute::Dimmer) < 0.01);
    assert!(val(&show, &st, 0.1, 21, Attribute::Dimmer) > 0.99);
    st.phaser_phase(&show, PhaseOp::Invert, None).unwrap();
    let line = st
        .programmer
        .lines
        .iter()
        .find(|l| l.phaser(&show).is_some())
        .unwrap();
    assert_eq!(line.phase[&fid(2)], 270.0);
    st.phaser_phase(&show, PhaseOp::Reset, None).unwrap();
    let line = st
        .programmer
        .lines
        .iter()
        .find(|l| l.phaser(&show).is_some())
        .unwrap();
    assert!(line.phase.is_empty());
}

#[test]
fn a_static_value_replaces_the_absolute_layer_only() {
    let (show, mut st) = setup(&[31]);
    let mut p = Phaser::wave(0, "", Attribute::Pan, 0.1, 0.9);
    p.steps[0].relative.insert(Attribute::Tilt, 0.1);
    p.steps[1].relative.insert(Attribute::Tilt, -0.1);
    st.apply_phaser(&show, p, 0.0).unwrap();
    // A value at step 1 edits step 1 of the phaser (MA3); Stomp then a
    // value makes it static.
    st.stomp(&show, None, &[Attribute::Pan], 0.0).unwrap();
    st.set_attribute(&show, Attribute::Pan, 0.4).unwrap();
    for t in [0.1, 0.37, 0.8] {
        assert!((val(&show, &st, t, 31, Attribute::Pan) - 0.4).abs() < 1e-4);
    }
    // The relative Tilt layer keeps running.
    let ph = st
        .programmer
        .lines
        .iter()
        .find_map(|l| l.phaser(&show))
        .unwrap();
    assert!(ph
        .steps
        .iter()
        .all(|s| !s.values.contains_key(&Attribute::Pan)));
    assert!(ph
        .steps
        .iter()
        .all(|s| s.relative.contains_key(&Attribute::Tilt)));
}

#[test]
fn a_static_value_leaves_a_relative_phaser_running() {
    let (show, mut st) = setup(&[31]);
    st.apply_phaser(&show, Phaser::circle(0, "", 0.1), 0.0)
        .unwrap();
    st.set_attribute(&show, Attribute::Pan, 0.4).unwrap();
    let a = val(&show, &st, 1.0, 31, Attribute::Pan);
    let b = val(&show, &st, 4.0, 31, Attribute::Pan);
    assert!((a - b).abs() > 0.01, "circle stopped: {a} {b}");
}

#[test]
fn phase_360_and_fan_follow_blocks() {
    // Four fixtures, Blocks 2: two places, so 0° and 180° (not 0/90/180/270).
    let (show, mut st) = setup(&[1, 2, 21, 22]);
    let m = pult_core::matricks::Matricks {
        x: pult_core::matricks::AxisMatricks {
            block: 2,
            ..Default::default()
        },
        ..Default::default()
    };
    st.set_matricks(&show, m);
    let mut p = Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0);
    p.transition = 0.0;
    st.apply_phaser(&show, p, 0.0).unwrap();
    let phases = |st: &EngineState| -> Vec<f32> {
        let line = st
            .programmer
            .lines
            .iter()
            .find(|l| l.phaser(&show).is_some())
            .unwrap();
        [1, 2, 21, 22]
            .iter()
            .map(|f| line.phase[&fid(*f)].round())
            .collect()
    };
    st.phaser_phase(&show, PhaseOp::Even, None).unwrap();
    assert_eq!(phases(&st), vec![0.0, 0.0, 180.0, 180.0]);
    // A 90° turn of the Phase encoder: the second block moves half of it
    // (two places), the first stays.
    st.phaser_phase(&show, PhaseOp::Fan(90.0), None).unwrap();
    assert_eq!(phases(&st), vec![0.0, 0.0, 225.0, 225.0]);
}

#[test]
fn phase_spread_0_thru_360_follows_blocks() {
    let (show, mut st) = setup(&[1, 2, 11, 12, 13, 14, 21, 22]);
    let m = pult_core::matricks::Matricks {
        x: pult_core::matricks::AxisMatricks {
            block: 2,
            ..Default::default()
        },
        ..Default::default()
    };
    st.set_matricks(&show, m);
    let mut p = Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0);
    p.transition = 0.0;
    st.apply_phaser(&show, p, 0.0).unwrap();
    st.phaser_phase(
        &show,
        PhaseOp::Spread {
            from: 0.0,
            to: 360.0,
        },
        None,
    )
    .unwrap();
    let line = st
        .programmer
        .lines
        .iter()
        .find(|l| l.phaser(&show).is_some())
        .unwrap();
    let ph: Vec<f32> = [1, 2, 11, 12, 13, 14, 21, 22]
        .iter()
        .map(|f| line.phase[&fid(*f)].round())
        .collect();
    assert_eq!(ph, vec![0.0, 0.0, 120.0, 120.0, 240.0, 240.0, 0.0, 0.0]);
}

#[test]
fn a_step_without_a_relative_value_adds_nothing() {
    // Moriz 12 Dec: Dim 0 / 100 with Rel -50 % on step 1 only. Step 2
    // has no relative value, so its peak stays at 100 % (it used to keep
    // step 1's -50 % and peak at 50 %).
    let mut p = Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0);
    p.transition = 0.0;
    p.steps[0].relative.insert(Attribute::Dimmer, -0.5);
    let rel = |x: f32| pult_core::phaser::layer_value(&p, &Attribute::Dimmer, x, true).unwrap();
    assert!((rel(0.1) + 0.5).abs() < 1e-4);
    assert!(rel(0.6).abs() < 1e-4);
    let abs = pult_core::phaser::layer_value(&p, &Attribute::Dimmer, 0.6, false).unwrap();
    assert!((abs - 1.0).abs() < 1e-4);
}
