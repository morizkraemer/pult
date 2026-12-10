//! Fast phasers at the 44 Hz output rate: a peak narrower than a frame
//! must still go out at full every cycle (Moriz, 10 Dec: a 0 → 100 snap
//! with a decay at 400 BPM peaked at 67-98 %, a different height each
//! cycle).

use pult_core::model::{AttrLayer, PhaserStep};
use pult_core::sample::sample_show;
use pult_core::*;

const FPS: f64 = 44.0;

/// Moriz's phaser: step 1 = 0 for 0.02 beats (the snap up), step 2 = 100
/// for one beat decaying steeply, then a rest to the 2-beat measure.
fn snap_decay(bpm: f32) -> Phaser {
    let mut p = Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0);
    let mut a = PhaserStep::new([(Attribute::Dimmer, 0.0)].into_iter().collect());
    a.width = Some(0.02);
    a.ease.insert(Attribute::Dimmer, [0.0, -1.0]);
    let mut b = PhaserStep::new([(Attribute::Dimmer, 1.0)].into_iter().collect());
    b.width = Some(1.0);
    b.transition = Some(1.0);
    b.ease.insert(Attribute::Dimmer, [2.0, 0.0]);
    p.steps = vec![a, b];
    p.measure = Some(2.0);
    p.transition = 1.0;
    p.layers.insert(
        Attribute::Dimmer,
        AttrLayer {
            bpm: Some(bpm),
            ..Default::default()
        },
    );
    p
}

/// Highest dimmer value of fixture 1 in each cycle, sampled at 44 Hz.
fn peaks(st: &mut EngineState, show: &Show, span: f64, cycle: f64) -> Vec<f32> {
    st.frame_span = span;
    let mut out: Vec<f32> = Vec::new();
    for k in 0..(FPS * 3.0) as usize {
        let t = 10.0 + k as f64 / FPS;
        let c = ((t - 10.0) / cycle) as usize;
        let v = pult_core::render::resolve(show, st, t)
            .get(&fid(1))
            .and_then(|v| v.get(&Attribute::Dimmer))
            .copied()
            .unwrap_or(0.0);
        if out.len() <= c {
            out.push(0.0);
        }
        out[c] = out[c].max(v);
    }
    out.pop(); // last cycle may be cut short
    out
}

fn setup() -> (Show, EngineState) {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.apply_phaser(&show, snap_decay(400.0), 0.0).unwrap();
    (show, st)
}

#[test]
fn point_sampling_misses_the_peak() {
    // Without the frame span (old behaviour) the peak height wanders.
    let (show, mut st) = setup();
    let p = peaks(&mut st, &show, 0.0, 0.3);
    assert!(p.iter().any(|v| *v < 0.9), "{p:?}");
}

#[test]
fn every_cycle_peaks_at_full() {
    let (show, mut st) = setup();
    let p = peaks(&mut st, &show, 1.0 / FPS, 0.3);
    assert!(p.len() >= 8);
    for v in &p {
        assert!((v - 1.0).abs() < 1e-6, "{p:?}");
    }
}

#[test]
fn slow_phasers_look_the_same() {
    // A slow wave: catching its turning points changes values by at most
    // what one frame of travel near a peak can change (tiny).
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    st.apply_phaser(&show, Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0), 0.0)
        .unwrap();
    for k in 0..200 {
        let t = 5.0 + k as f64 / FPS;
        st.frame_span = 0.0;
        let a = pult_core::render::resolve(&show, &st, t)[&fid(1)][&Attribute::Dimmer];
        st.frame_span = 1.0 / FPS;
        let b = pult_core::render::resolve(&show, &st, t)[&fid(1)][&Attribute::Dimmer];
        assert!((a - b).abs() < 0.01, "t {t}: {a} vs {b}");
    }
}

#[test]
fn turning_points_follow_direction_and_skip_monotonic_steps() {
    let p = snap_decay(400.0);
    let d = Attribute::Dimmer;
    // Passed the peak at 0.01 between 0.0 and 0.05: show the peak.
    assert_eq!(phaser::catch_extreme(&p, &d, None, 0.0, 0.05, 0.05), 0.01);
    // Nothing turned between 0.1 and 0.15.
    assert_eq!(phaser::catch_extreme(&p, &d, None, 0.1, 0.15, 0.05), 0.15);
    // Across the wrap: rest start (0.51) is a turning point, not passed here.
    assert_eq!(phaser::catch_extreme(&p, &d, None, 0.98, 0.03, 0.05), 0.01);
    // A whole cycle in one frame: leave it alone.
    assert_eq!(phaser::catch_extreme(&p, &d, None, 0.0, 0.05, 1.5), 0.05);
    // Three steps going up then down: the middle step of a ramp is no peak.
    let mut r = Phaser::wave(0, "", d.clone(), 0.0, 1.0);
    r.steps = [0.0, 0.5, 1.0]
        .iter()
        .map(|v| PhaserStep::new([(d.clone(), *v)].into_iter().collect()))
        .collect();
    r.measure = None;
    let third = 1.0 / 3.0;
    assert_eq!(
        phaser::catch_extreme(&r, &d, None, third - 0.01, third + 0.01, 0.02),
        third + 0.01
    );
    assert!(
        (phaser::catch_extreme(&r, &d, None, 2.0 * third - 0.01, 2.0 * third + 0.01, 0.02)
            - 2.0 * third)
            .abs()
            < 1e-6
    );
}
