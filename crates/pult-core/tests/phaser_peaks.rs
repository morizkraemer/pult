//! Fast phasers at a fixed output rate: every cycle must go out as the
//! same frames (Moriz, 10 Dec: a 0 → 100 snap with a decay at 400-500 BPM
//! peaked at 67-98 %, and later flashed brighter every few cycles when a
//! frame landed on the 10 ms rise).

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
fn every_cycle_is_the_same_frames() {
    // 400 BPM, 2 beats: 300 ms = 13.2 frames at 44 Hz, 9 at 30 Hz.
    for fps in [44.0, 30.0, 37.0] {
        let (show, mut st) = setup();
        st.frame_span = 1.0 / fps;
        let frames: Vec<u8> = (0..(fps * 4.0) as usize)
            .map(|k| {
                let t = 10.0 + k as f64 / fps;
                let v = pult_core::render::resolve(&show, &st, t)[&fid(1)][&Attribute::Dimmer];
                (v * 255.0).round() as u8
            })
            .collect();
        // Each flash: from a 255 to the next zero.
        let mut flashes: Vec<Vec<u8>> = Vec::new();
        for v in frames {
            if v == 255 {
                flashes.push(vec![]);
            }
            if let Some(f) = flashes.last_mut() {
                if v > 0 && (f.is_empty() || *f.last().unwrap() > 0) {
                    f.push(v);
                }
            }
        }
        flashes.pop(); // may be cut short
        assert!(flashes.len() >= 8, "{fps}: {flashes:?}");
        // The same frames every time, apart from the very last one of the
        // tail (whether a frame lands before the rest begins).
        for f in &flashes {
            let a = &flashes[0];
            let k = a.len().min(f.len()) - 1;
            assert_eq!(f[..k], a[..k], "{fps}: {flashes:?}");
        }
    }
}

#[test]
fn smooth_phasers_are_sampled_as_before() {
    // A smooth wave has no sharp edges: frames show it exactly as plain
    // sampling does.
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
        assert_eq!(a, b, "t {t}");
    }
}

#[test]
fn frame_lock_only_at_sharp_edges() {
    let d = Attribute::Dimmer;
    let mut p = snap_decay(400.0);
    // Edges: the peak at 0.01 (reached in 3 ms) and the rest at 0.51.
    assert_eq!(phaser::frame_lock(&p, &d, None, 0.05, 0.05), 0.01);
    assert!((phaser::frame_lock(&p, &d, None, 0.13, 0.05) - 0.11).abs() < 1e-6);
    assert!((phaser::frame_lock(&p, &d, None, 0.52, 0.05) - 0.51).abs() < 1e-6);
    // A whole cycle per frame: leave it alone.
    assert_eq!(phaser::frame_lock(&p, &d, None, 0.05, 1.5), 0.05);
    // With short frames the 3 ms rise is slower than a frame: no edge.
    assert_eq!(phaser::frame_lock(&p, &d, None, 0.05, 0.005), 0.05);
    p.direction = pult_core::model::PhaserDirection::Backward;
    assert!((phaser::frame_lock(&p, &d, None, 0.005, 0.05) - 0.01).abs() < 1e-6);
    // A smooth wave has no sharp edges: plain sampling.
    let w = Phaser::wave(0, "", d.clone(), 0.0, 1.0);
    assert_eq!(phaser::frame_lock(&w, &d, None, 0.3, 0.05), 0.3);
}
