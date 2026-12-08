//! Phaser maths: where in its cycle a fixture is, and what value a phaser
//! gives an attribute at that point. Pure functions, used by the render.

use crate::attribute::Attribute;
use crate::model::{Phaser, PhaserMode};

/// Attributes a phaser drives (any attribute set in any step).
pub fn attributes(p: &Phaser) -> Vec<Attribute> {
    let mut out: Vec<Attribute> = p
        .steps
        .iter()
        .flat_map(|s| s.values.keys().cloned())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Where the `index`-th of `count` fixtures sits in the spread, after
/// Blocks and Wings: (slot, slots). Fixtures with the same slot share a
/// phase.
pub fn spread_slot(p: &Phaser, index: usize, count: usize) -> (usize, usize) {
    let blocks = p.blocks.max(1) as usize;
    let mut i = index / blocks;
    let mut n = count.div_ceil(blocks);
    let wings = p.wings.max(1) as usize;
    if wings > 1 && n > 0 {
        let part = n.div_ceil(wings);
        let wing = i / part;
        let k = i % part;
        i = if wing % 2 == 1 { part - 1 - k } else { k };
        n = part;
    }
    (i, n)
}

/// Cycle position 0..1 for the `index`-th of `count` fixtures at time `t`
/// seconds with speed multiplier `speed`.
pub fn cycle_position(p: &Phaser, t: f64, speed: f32, index: usize, count: usize) -> f32 {
    let (i, n) = spread_slot(p, index, count);
    slot_position(p, t, speed, i, n)
}

/// Cycle position 0..1 of a fixture in spread slot `i` of `n` at time `t`.
pub fn slot_position(p: &Phaser, t: f64, speed: f32, i: usize, n: usize) -> f32 {
    let spread = if n == 0 {
        0.0
    } else {
        (p.phase_to - p.phase_from) as f64 * i as f64 / n as f64
    };
    let phase = (p.phase_from as f64 + spread) / 360.0;
    let x = t * p.bpm as f64 / 60.0 * speed as f64 + phase;
    x.rem_euclid(1.0) as f32
}

/// Cycle position 0..1 of spread slot `i` of `n` when the phaser has run
/// `cycles` cycles (see `EngineState::phaser_cycles`).
pub fn slot_position_at(p: &Phaser, cycles: f64, i: usize, n: usize) -> f32 {
    let spread = if n == 0 {
        0.0
    } else {
        (p.phase_to - p.phase_from) as f64 * i as f64 / n as f64
    };
    let phase = (p.phase_from as f64 + spread) / 360.0;
    (cycles + phase).rem_euclid(1.0) as f32
}

/// Cycles per second at speed multiplier `speed`.
pub fn rate(p: &Phaser, speed: f32) -> f64 {
    p.bpm.max(0.0) as f64 / 60.0 * speed as f64
}

/// When each step runs in the cycle (start, duration; 0..1), Width
/// applied, MA3 style: Width is how long a step lasts, so steps narrower
/// than 100 % follow on sooner and the motion finishes early in the cycle
/// (a dimmer wave at 50 % is a smooth pulse in the first half, then off).
pub fn timeline(p: &Phaser) -> (Vec<f32>, Vec<f32>) {
    let starts = step_starts(p);
    let n = starts.len();
    let mut s = Vec::with_capacity(n);
    let mut d = Vec::with_capacity(n);
    let mut at = 0.0;
    for (i, st) in p.steps.iter().enumerate() {
        let len = if i + 1 < n { starts[i + 1] } else { 1.0 } - starts[i];
        let w = st.width.unwrap_or(p.width).clamp(0.0, 1.0);
        s.push(at);
        d.push(len * w);
        at += len * w;
    }
    (s, d)
}

/// Start of every step in the cycle (0..1), from the step lengths.
pub fn step_starts(p: &Phaser) -> Vec<f32> {
    let total: f32 = p.steps.iter().map(|s| s.length.max(0.0)).sum();
    let n = p.steps.len();
    let mut out = Vec::with_capacity(n);
    let mut acc = 0.0;
    for s in &p.steps {
        out.push(if total > 0.0 {
            acc / total
        } else {
            out.len() as f32 / n as f32
        });
        acc += s.length.max(0.0);
    }
    out
}

/// MA3 Accel / Decel (proportional) as a cubic Hermite fade from 0 to 1:
/// the start and end slopes are (1 + accel) and (1 + decel) times the
/// straight line's. -1 = flat (eased), 0 = linear, 2 = steep; clamped to
/// -1..2 so the fade never overshoots.
pub fn fade(accel: f32, decel: f32, u: f32) -> f32 {
    let m0 = 1.0 + accel.clamp(-1.0, 2.0);
    let m1 = 1.0 + decel.clamp(-1.0, 2.0);
    let (u2, u3) = (u * u, u * u * u);
    (-2.0 * u3 + 3.0 * u2) + m0 * (u3 - 2.0 * u2 + u) + m1 * (u3 - u2)
}

/// Value of one attribute at cycle position `x` (0..1), Size applied.
/// `None` if no step sets the attribute.
pub fn value(p: &Phaser, attr: &Attribute, x: f32) -> Option<f32> {
    let n = p.steps.len();
    let first = p.steps.iter().find_map(|s| s.values.get(attr).copied())?;
    // Fill gaps: a step without the attribute keeps the previous step's value.
    let mut vals = Vec::with_capacity(n);
    let mut last = first;
    for s in &p.steps {
        if let Some(v) = s.values.get(attr) {
            last = *v;
        }
        vals.push(last);
    }

    let x = x.rem_euclid(1.0);
    let (starts, durs) = timeline(p);
    let end = starts[n - 1] + durs[n - 1];
    if x >= end {
        // After the last step (widths below 100 %): intensity is off, other
        // attributes rest where the cycle ends, at step 1's value.
        let v = if attr.is_intensity() { 0.0 } else { vals[0] };
        return Some(sized(p, attr, &vals, v));
    }
    let i = starts.iter().rposition(|s| *s <= x).unwrap_or(0);
    let local = if durs[i] > 0.0 {
        ((x - starts[i]) / durs[i]).min(1.0)
    } else {
        0.0
    };
    let step = &p.steps[i];

    let a = vals[i];
    let b = vals[(i + 1) % n];
    let tr = step.transition.unwrap_or(p.transition).clamp(0.0, 1.0);
    let v = if tr > 0.0 && local > 1.0 - tr {
        let u = (local - (1.0 - tr)) / tr;
        let next = &p.steps[(i + 1) % n];
        a + (b - a) * fade(step.accel, next.decel, u)
    } else {
        a
    };
    Some(sized(p, attr, &vals, v))
}

fn sized(p: &Phaser, attr: &Attribute, vals: &[f32], v: f32) -> f32 {
    let size = p.size.max(0.0);
    if size == 1.0 {
        return v;
    }
    if attr.is_intensity() || p.mode == PhaserMode::Relative {
        return v * size;
    }
    let lo = vals.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = vals.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mid = (lo + hi) / 2.0;
    mid + (v - mid) * size
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PhaserStep;

    fn phaser(steps: &[f32], transition: f32, width: f32) -> Phaser {
        let mut p = Phaser::wave(1, "t", Attribute::Dimmer, 0.0, 1.0);
        p.steps = steps
            .iter()
            .map(|v| PhaserStep::new([(Attribute::Dimmer, *v)].into_iter().collect()))
            .collect();
        p.width = width;
        p.transition = transition;
        p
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
    fn narrow_width_is_a_smooth_pulse_then_off() {
        // Moriz, 8 Dec: a 0 → 100 wave at width 50 % snapped up and down.
        let p = phaser(&[0.0, 1.0], 1.0, 0.5);
        let d = Attribute::Dimmer;
        approx(value(&p, &d, 0.0).unwrap(), 0.0);
        approx(value(&p, &d, 0.125).unwrap(), 0.5);
        approx(value(&p, &d, 0.25).unwrap(), 1.0);
        approx(value(&p, &d, 0.375).unwrap(), 0.5);
        approx(value(&p, &d, 0.6).unwrap(), 0.0);
        approx(value(&p, &d, 0.99).unwrap(), 0.0);
        // No jumps anywhere in the cycle.
        let mut prev = value(&p, &d, 0.0).unwrap();
        for k in 1..=1000 {
            let v = value(&p, &d, k as f32 / 1000.0).unwrap();
            assert!((v - prev).abs() < 0.02, "jump at {k}: {prev} -> {v}");
            prev = v;
        }
        // Other attributes rest at step 1 after the motion.
        let mut pan = Phaser::wave(1, "p", Attribute::Pan, 0.2, 0.8);
        pan.width = 0.5;
        approx(value(&pan, &Attribute::Pan, 0.8).unwrap(), 0.2);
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
        p.steps[1].values.clear();
        p.steps[1].values.insert(Attribute::Pan, 1.0);
        approx(value(&p, &Attribute::Dimmer, 0.75).unwrap(), 0.2);
        approx(value(&p, &Attribute::Pan, 0.25).unwrap(), 1.0);
        assert_eq!(value(&p, &Attribute::Tilt, 0.0), None);
    }

    #[test]
    fn step_lengths_move_steps_in_time() {
        let mut p = phaser(&[1.0, 0.0], 0.0, 1.0);
        p.steps[0].length = 3.0; // step 1 takes 75 % of the cycle
        let d = Attribute::Dimmer;
        assert_eq!(step_starts(&p), vec![0.0, 0.75]);
        approx(value(&p, &d, 0.7).unwrap(), 1.0);
        approx(value(&p, &d, 0.8).unwrap(), 0.0);
    }

    #[test]
    fn per_step_width_and_transition_override() {
        let mut p = phaser(&[1.0, 1.0], 0.0, 1.0);
        p.steps[1].width = Some(0.5);
        let d = Attribute::Dimmer;
        approx(value(&p, &d, 0.2).unwrap(), 1.0);
        approx(value(&p, &d, 0.9).unwrap(), 0.0);
        let mut p = phaser(&[1.0, 0.0], 0.0, 1.0);
        p.steps[0].transition = Some(1.0);
        approx(value(&p, &d, 0.25).unwrap(), 0.5); // fading
        approx(value(&p, &d, 0.75).unwrap(), 0.0); // hard cut back
    }

    #[test]
    fn linear_curves_fade_in_a_straight_line() {
        let mut p = phaser(&[1.0, 0.0], 1.0, 1.0);
        for s in &mut p.steps {
            s.accel = 0.0;
            s.decel = 0.0;
        }
        approx(value(&p, &Attribute::Dimmer, 0.125).unwrap(), 0.75);
    }

    #[test]
    fn size_scales_the_swing() {
        let mut p = phaser(&[1.0, 0.0], 0.0, 1.0);
        p.size = 0.5;
        approx(value(&p, &Attribute::Dimmer, 0.1).unwrap(), 0.5);
        p.steps = vec![
            PhaserStep::new([(Attribute::Pan, 0.2)].into_iter().collect()),
            PhaserStep::new([(Attribute::Pan, 0.8)].into_iter().collect()),
        ];
        approx(value(&p, &Attribute::Pan, 0.1).unwrap(), 0.35);
        p.mode = PhaserMode::Relative;
        approx(value(&p, &Attribute::Pan, 0.1).unwrap(), 0.1);
    }

    #[test]
    fn blocks_and_wings_shape_the_spread() {
        let mut p = phaser(&[1.0, 0.0], 0.0, 1.0);
        p.blocks = 2;
        assert_eq!(
            (0..4).map(|k| spread_slot(&p, k, 4)).collect::<Vec<_>>(),
            vec![(0, 2), (0, 2), (1, 2), (1, 2)]
        );
        p.blocks = 0;
        p.wings = 2;
        assert_eq!(
            (0..6).map(|k| spread_slot(&p, k, 6).0).collect::<Vec<_>>(),
            vec![0, 1, 2, 2, 1, 0]
        );
    }

    #[test]
    fn old_bare_steps_still_load() {
        let p: PhaserStep = serde_json::from_str(r#"{"Dimmer":0.5}"#).unwrap();
        assert_eq!(p.values[&Attribute::Dimmer], 0.5);
        assert_eq!(p.length, 1.0);
        let q: PhaserStep = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(p, q);
    }

    #[test]
    fn accel_decel_shape_the_fade_like_ma3() {
        // -1 = eased (flat at both ends), 0 = linear, 2 = abrupt.
        approx(fade(0.0, 0.0, 0.25), 0.25);
        assert!(fade(-1.0, -1.0, 0.1) < 0.05);
        assert!(fade(2.0, 2.0, 0.1) > 0.2);
        approx(fade(-1.0, -1.0, 0.5), 0.5);
        approx(fade(2.0, -1.0, 1.0), 1.0);
        // Never overshoots, however far it is turned.
        for k in 0..=20 {
            let u = k as f32 / 20.0;
            let v = fade(5.0, 5.0, u);
            assert!((0.0..=1.0).contains(&v), "{u}: {v}");
        }
    }

    #[test]
    fn old_curves_load_as_accel_decel() {
        let s: crate::model::PhaserStep = serde_json::from_str(
            r#"{"values":{"Dimmer":1},"curve_in":"linear","curve_out":"sine"}"#,
        )
        .unwrap();
        assert_eq!((s.accel, s.decel), (-1.0, 0.0));
        let s: crate::model::PhaserStep =
            serde_json::from_str(r#"{"values":{"Dimmer":1}}"#).unwrap();
        assert_eq!((s.accel, s.decel), (-1.0, -1.0));
        let json = serde_json::to_string(&s).unwrap();
        assert!(
            json.contains("\"accel\":-1.0") && !json.contains("curve"),
            "{json}"
        );
    }
}
