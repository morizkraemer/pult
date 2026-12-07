//! Phaser maths: where in its cycle a fixture is, and what value a phaser
//! gives an attribute at that point. Pure functions, used by the render.

use crate::attribute::Attribute;
use crate::model::Phaser;
use std::f32::consts::PI;

/// Attributes a phaser drives (any attribute set in any step).
pub fn attributes(p: &Phaser) -> Vec<Attribute> {
    let mut out: Vec<Attribute> = p.steps.iter().flat_map(|s| s.keys().cloned()).collect();
    out.sort();
    out.dedup();
    out
}

/// Cycle position 0..1 for the `index`-th of `count` fixtures at time `t`
/// seconds with speed multiplier `speed`.
pub fn cycle_position(p: &Phaser, t: f64, speed: f32, index: usize, count: usize) -> f32 {
    let spread = if count == 0 {
        0.0
    } else {
        (p.phase_to - p.phase_from) as f64 * index as f64 / count as f64
    };
    let phase = (p.phase_from as f64 + spread) / 360.0;
    let x = t * p.bpm as f64 / 60.0 * speed as f64 + phase;
    x.rem_euclid(1.0) as f32
}

/// Value of one attribute at cycle position `x` (0..1). `None` if no step
/// sets the attribute.
pub fn value(p: &Phaser, attr: &Attribute, x: f32) -> Option<f32> {
    let n = p.steps.len();
    let first = p.steps.iter().find_map(|s| s.get(attr).copied())?;
    // Fill gaps: a step without the attribute keeps the previous step's value.
    let mut vals = Vec::with_capacity(n);
    let mut last = first;
    for s in &p.steps {
        if let Some(v) = s.get(attr) {
            last = *v;
        }
        vals.push(last);
    }

    let pos = x.rem_euclid(1.0) * n as f32;
    let i = (pos.floor() as usize).min(n - 1);
    let mut local = pos - i as f32;

    let width = p.width.clamp(0.0, 1.0);
    if attr.is_intensity() && width < 1.0 {
        if local >= width {
            return Some(0.0);
        }
        local /= width.max(f32::EPSILON);
    }

    let a = vals[i];
    let b = vals[(i + 1) % n];
    let tr = p.transition.clamp(0.0, 1.0);
    if tr > 0.0 && local > 1.0 - tr {
        let u = (local - (1.0 - tr)) / tr;
        let eased = (1.0 - (PI * u).cos()) / 2.0;
        Some(a + (b - a) * eased)
    } else {
        Some(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PhaserMode;

    fn phaser(steps: &[f32], transition: f32, width: f32) -> Phaser {
        Phaser {
            id: 1,
            name: "t".into(),
            steps: steps
                .iter()
                .map(|v| [(Attribute::Dimmer, *v)].into_iter().collect())
                .collect(),
            mode: PhaserMode::Absolute,
            bpm: 60.0,
            phase_from: 0.0,
            phase_to: 360.0,
            width,
            transition,
            speed_master: None,
        }
    }

    fn approx(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-4, "{a} != {b}");
    }

    #[test]
    fn two_step_full_transition_is_a_smooth_wave() {
        let p = phaser(&[1.0, 0.0], 1.0, 1.0);
        let d = Attribute::Dimmer;
        approx(value(&p, &d, 0.0).unwrap(), 1.0);
        approx(value(&p, &d, 0.25).unwrap(), 0.5);
        approx(value(&p, &d, 0.5).unwrap(), 0.0);
        approx(value(&p, &d, 0.75).unwrap(), 0.5);
    }

    #[test]
    fn no_transition_is_a_chase() {
        let p = phaser(&[1.0, 0.0, 0.0, 0.0], 0.0, 1.0);
        let d = Attribute::Dimmer;
        approx(value(&p, &d, 0.1).unwrap(), 1.0);
        approx(value(&p, &d, 0.3).unwrap(), 0.0);
        approx(value(&p, &d, 0.99).unwrap(), 0.0);
    }

    #[test]
    fn width_cuts_intensity_short() {
        let p = phaser(&[1.0], 0.0, 0.25);
        let d = Attribute::Dimmer;
        approx(value(&p, &d, 0.1).unwrap(), 1.0);
        approx(value(&p, &d, 0.5).unwrap(), 0.0);
    }

    #[test]
    fn phase_spreads_over_fixtures() {
        let p = phaser(&[1.0, 0.0], 0.0, 1.0);
        // 60 bpm = one cycle per second; 4 fixtures over 360° = quarter steps.
        approx(cycle_position(&p, 0.0, 1.0, 0, 4), 0.0);
        approx(cycle_position(&p, 0.0, 1.0, 1, 4), 0.25);
        approx(cycle_position(&p, 0.0, 1.0, 3, 4), 0.75);
        approx(cycle_position(&p, 1.5, 1.0, 0, 4), 0.5);
        approx(cycle_position(&p, 1.5, 2.0, 0, 4), 0.0);
    }

    #[test]
    fn missing_steps_hold_previous_value() {
        let mut p = phaser(&[0.2, 0.0], 0.0, 1.0);
        p.steps[1].clear();
        p.steps[1].insert(Attribute::Pan, 1.0);
        approx(value(&p, &Attribute::Dimmer, 0.75).unwrap(), 0.2);
        approx(value(&p, &Attribute::Pan, 0.25).unwrap(), 1.0);
        assert_eq!(value(&p, &Attribute::Tilt, 0.0), None);
    }
}
