//! A hard flash shorter than a frame (Moriz, 22 Dec): Dimmer 100 for 25 %
//! of the cycle, 0 for the rest, measure 1, at 30 fps. A dot2 with the
//! same effect shows every flash for at least one frame; Pult lost about
//! one in five at 560 BPM (one frame passed both the flash and the drop
//! after it and showed the drop). Above one frame of flash nothing may
//! change: on average the light stays on for the width.

use pult_core::sample::sample_show;
use pult_core::*;

const FPS: f64 = 30.0;

/// The programmer phaser from the live show, as the UI built it.
fn flash(bpm: f32) -> Phaser {
    levels(bpm, 1.0, 0.0)
}

/// The same flash between two other levels.
fn levels(bpm: f32, high: f32, low: f32) -> Phaser {
    serde_json::from_value(serde_json::json!({
        "bpm": 60, "id": 1, "layers": {"Dimmer": {"bpm": bpm}}, "measure": 1,
        "mode": "absolute", "name": "", "phase_from": 0, "phase_to": 0, "size": 1,
        "steps": [
            {"accel": 0, "decel": 0, "own": ["width", "transition"], "transition": 0,
             "values": {"Dimmer": high}, "width": 0.25},
            {"accel": 0, "decel": 0, "own": ["width", "transition"], "transition": 0,
             "values": {"Dimmer": low}, "width": 0.75}
        ],
        "stop_fade": 1, "timing": 2, "transition": 1, "width": 1
    }))
    .expect("phaser json")
}

/// Fixture 1's dimmer, frame by frame, for `secs` at 30 fps.
fn frames(bpm: f32, secs: f64) -> Vec<f32> {
    frames_of(flash(bpm), secs)
}

fn frames_of(p: Phaser, secs: f64) -> Vec<f32> {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    st.apply_phaser(&show, p, 0.0).unwrap();
    st.frame_span = 1.0 / FPS;
    (0..(FPS * secs) as usize)
        .map(|k| {
            let t = 10.0 + k as f64 / FPS;
            pult_core::render::resolve(&show, &st, t)
                .get(&fid(1))
                .and_then(|v| v.get(&Attribute::Dimmer))
                .copied()
                .unwrap_or(0.0)
        })
        .collect()
}

/// Rising edges: frames at full after a frame below it.
fn flashes(f: &[f32]) -> usize {
    f.windows(2).filter(|w| w[0] < 0.5 && w[1] > 0.5).count()
}

#[test]
fn every_flash_gets_a_frame_when_it_is_shorter_than_one() {
    for bpm in [560.4_f32, 681.0, 600.0, 500.0] {
        let secs = 8.0;
        let f = frames(bpm, secs);
        let cycles = bpm as f64 / 60.0 * secs;
        let n = flashes(&f) as f64;
        // Every cycle flashes (±1 for the cycles cut at the ends).
        assert!(
            (n - cycles).abs() <= 1.5,
            "{bpm} BPM: {n} flashes, {cycles:.1} cycles"
        );
        // Only full or off: a hard flash.
        assert!(
            f.iter().all(|v| *v < 1e-6 || (*v - 1.0).abs() < 1e-6),
            "{bpm} BPM: {f:?}"
        );
    }
}

#[test]
fn a_flash_longer_than_a_frame_keeps_its_width() {
    // 340 BPM: flash 44 ms, 1.3 frames; 213 BPM: 70 ms. Speeds that are no
    // whole number of frames, else every cycle samples the same spot. On
    // average the light is on for the width (25 %), like the dot2 measured.
    for bpm in [340.0_f32, 213.0, 127.0] {
        let f = frames(bpm, 12.0);
        let on = f.iter().filter(|v| **v > 0.5).count() as f64 / f.len() as f64;
        assert!((on - 0.25).abs() < 0.03, "{bpm} BPM: on {on:.3}");
        let cycles = bpm as f64 / 60.0 * 12.0;
        assert!((flashes(&f) as f64 - cycles).abs() <= 1.5, "{bpm} BPM");
    }
}

#[test]
fn a_flash_between_other_levels_is_caught_too() {
    // 20 % up to 60 % and back: what counts is that the level changes,
    // not that it reaches full.
    let f = frames_of(levels(560.4, 0.6, 0.2), 8.0);
    let ups = f.windows(2).filter(|w| w[0] < 0.4 && w[1] > 0.4).count() as f64;
    let cycles = 560.4 / 60.0 * 8.0;
    assert!(
        (ups - cycles).abs() <= 1.5,
        "{ups} flashes, {cycles:.1} cycles"
    );
    assert!(
        f.iter()
            .all(|v| (v - 0.2).abs() < 1e-6 || (v - 0.6).abs() < 1e-6),
        "{f:?}"
    );
}
