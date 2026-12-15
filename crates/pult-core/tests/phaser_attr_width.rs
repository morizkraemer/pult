//! MA3 Width per attribute (Moriz, 15 Dec): moving the Tilt step in time
//! with Dimmer unticked must leave the dimmer curve alone.

use pult_core::model::PhaserStep;
use pult_core::*;

fn two_steps() -> Phaser {
    let st = |d: f32, t: f32| {
        let mut s = PhaserStep::new(
            [(Attribute::Dimmer, d), (Attribute::Tilt, t)]
                .into_iter()
                .collect(),
        );
        s.accel = 0.0;
        s.decel = 0.0;
        s
    };
    Phaser {
        steps: vec![st(0.0, 0.2), st(1.0, 0.8)],
        timing: 2,
        width: 1.0,
        ..Phaser::default()
    }
}

#[test]
fn an_attribute_with_its_own_widths_keeps_the_others_timing() {
    let mut p = two_steps();
    let dim_before: Vec<f32> = (0..10)
        .map(|k| pult_core::phaser::value(&p, &Attribute::Dimmer, k as f32 / 10.0).unwrap())
        .collect();
    // Tilt step 2 starts at 80 % of the cycle instead of 50 %.
    p.steps[0].widths.insert(Attribute::Tilt, 1.6);
    p.steps[1].widths.insert(Attribute::Tilt, 0.4);
    let dim_after: Vec<f32> = (0..10)
        .map(|k| pult_core::phaser::value(&p, &Attribute::Dimmer, k as f32 / 10.0).unwrap())
        .collect();
    assert_eq!(dim_before, dim_after, "the dimmer keeps its timing");
    let (s, _) = pult_core::phaser::timeline_of(&p, &Attribute::Tilt);
    assert!((s[1] - 0.8).abs() < 1e-5, "{s:?}");
    // Tilt reaches step 2 at 80 %, not at 50 %.
    let t = |x: f32| pult_core::phaser::value(&p, &Attribute::Tilt, x).unwrap();
    assert!((t(0.8) - 0.8).abs() < 1e-4, "{}", t(0.8));
    assert!(t(0.5) < 0.6, "{}", t(0.5));
    // Same cycle length (widths scaled to the phaser's 2 beats).
    assert_eq!(p.cycle_beats(), 2.0);
    // Saved and loaded.
    let json = serde_json::to_string(&p).unwrap();
    let back: Phaser = serde_json::from_str(&json).unwrap();
    assert_eq!(back, p);
}
