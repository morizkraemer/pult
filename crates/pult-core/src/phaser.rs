//! Phaser maths: where in its cycle a fixture is, and what value a phaser
//! gives an attribute at that point. Pure functions, used by the render.

use crate::attribute::Attribute;
use crate::model::{FixtureId, Phaser, PhaserDirection, PhaserMode};

/// One unit (fixture or cell) as the step layers see it: its id and its
/// fixture's type (a step's Global layer is per fixture type).
#[derive(Debug, Clone, Copy)]
pub struct UnitKey<'a> {
    pub id: FixtureId,
    pub ty: &'a str,
}

impl<'a> UnitKey<'a> {
    pub fn of(u: &'a crate::model::Unit<'a>) -> Self {
        UnitKey {
            id: u.id,
            ty: &u.fixture.fixture_type,
        }
    }
}

/// Every attribute set in any step, in either layer.
pub fn attributes(p: &Phaser) -> Vec<Attribute> {
    let mut out: Vec<Attribute> = p
        .steps
        .iter()
        .flat_map(|s| {
            s.values
                .keys()
                .chain(s.relative.keys())
                .chain(s.types.values().flat_map(|v| v.keys()))
                .chain(s.fixtures.values().flat_map(|v| v.keys()))
                .cloned()
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Attributes the steps move: a relative layer, or absolute values that
/// change from step to step (see [`moves_absolute`]).
pub fn moving(p: &Phaser) -> Vec<Attribute> {
    attributes(p)
        .into_iter()
        .filter(|a| moves_absolute(p, a) || moves_relative(p, a))
        .collect()
}

/// True if any attribute moves: the content is a phaser, not a static look.
pub fn is_moving(p: &Phaser) -> bool {
    !moving(p).is_empty()
}

/// True if `p` has absolute values for `attr` in any step (fixed or
/// moving).
pub fn has_absolute(p: &Phaser, attr: &Attribute) -> bool {
    p.mode != PhaserMode::Relative && p.steps.iter().any(|s| step_has_absolute(s, attr))
}

pub(crate) fn step_has_absolute(s: &crate::model::PhaserStep, attr: &Attribute) -> bool {
    s.values.contains_key(attr)
        || s.types.values().any(|v| v.contains_key(attr))
        || s.fixtures.values().any(|v| v.contains_key(attr))
}

/// True if the steps move `attr`'s absolute value (MA3: a value in one
/// step stays put, values in more steps run through them). An intensity
/// set in one step still moves when the cycle has a rest (it goes out
/// there). A relative layer alone moves the attribute around whatever
/// value it has; see [`moves_relative`].
pub fn moves_absolute(p: &Phaser, attr: &Attribute) -> bool {
    if p.mode == PhaserMode::Relative {
        return false;
    }
    match p
        .steps
        .iter()
        .filter(|s| step_has_absolute(s, attr))
        .count()
    {
        0 => false,
        1 => attr.is_intensity() && has_rest(p, attr),
        _ => true,
    }
}

/// True if `attr` has a relative layer (in relative mode: any value).
pub fn moves_relative(p: &Phaser, attr: &Attribute) -> bool {
    p.steps.iter().any(|s| {
        s.relative.contains_key(attr)
            || (p.mode == PhaserMode::Relative && s.values.contains_key(attr))
    })
}

/// True if the cycle ends before its Measure (a rest).
fn has_rest(p: &Phaser, attr: &Attribute) -> bool {
    let (starts, durs) = timeline_of(p, attr);
    let n = starts.len();
    n > 0 && starts[n - 1] + durs[n - 1] < 1.0 - 1e-4
}

/// The fixed absolute value the steps give one unit for `attr`: set in
/// one step only (see [`moves_absolute`]). Unit's own value, then its
/// fixture's, its fixture type's, then the shared one.
pub fn fixed_value(p: &Phaser, attr: &Attribute, unit: UnitKey) -> Option<f32> {
    if p.mode == PhaserMode::Relative || moves_absolute(p, attr) {
        return None;
    }
    p.steps
        .iter()
        .find_map(|s| layer_of_unit(p, s, attr, false, Some(unit)))
}

/// Every fixed value the steps put on `targets`, per unit, with the
/// sub-fixture rules of [`crate::model::Show::expand`].
pub fn fixed_values(
    show: &crate::model::Show,
    p: &Phaser,
    targets: &[FixtureId],
) -> Vec<(FixtureId, Attribute, f32)> {
    let mut out = Vec::new();
    for a in attributes(p) {
        if !has_absolute(p, &a) || moves_absolute(p, &a) {
            continue;
        }
        for id in show.expand(targets, &a) {
            let Some(u) = show.unit(id) else { continue };
            if let Some(v) = fixed_value(p, &a, UnitKey::of(&u)) {
                out.push((id, a.clone(), v));
            }
        }
    }
    out
}

/// Every fixed value (absolute, set in one step only) with its level.
pub fn fixed_entries(p: &Phaser) -> Vec<(crate::model::Level, Attribute, f32)> {
    use crate::model::Level;
    let mut out = Vec::new();
    if p.mode == PhaserMode::Relative {
        return out;
    }
    for s in &p.steps {
        let layers = std::iter::once((Level::Shared, &s.values))
            .chain(s.types.iter().map(|(t, v)| (Level::Type(t.clone()), v)))
            .chain(s.fixtures.iter().map(|(f, v)| (Level::Fixture(*f), v)));
        for (level, vals) in layers {
            for (a, v) in vals {
                if !moves_absolute(p, a) {
                    out.push((level.clone(), a.clone(), *v));
                }
            }
        }
    }
    out
}

/// Takes the fixed values (absolute, set in one step only) out of the
/// steps, leaving what moves.
pub fn strip_fixed(p: &mut Phaser) {
    let fixed: Vec<Attribute> = attributes(p)
        .into_iter()
        .filter(|a| has_absolute(p, a) && !moves_absolute(p, a))
        .collect();
    for s in &mut p.steps {
        for a in &fixed {
            s.values.remove(a);
            for v in s.types.values_mut().chain(s.fixtures.values_mut()) {
                v.remove(a);
            }
        }
        s.types.retain(|_, v| !v.is_empty());
        s.fixtures.retain(|_, v| !v.is_empty());
    }
}

/// The values of one layer in a step: absolute (`rel` false) or relative.
/// A phaser in relative mode keeps its `values` in the relative layer.
fn layer_of(p: &Phaser, s: &crate::model::PhaserStep, attr: &Attribute, rel: bool) -> Option<f32> {
    layer_of_unit(p, s, attr, rel, None)
}

/// [`layer_of`] for one unit: its own absolute value in the step (MA3
/// steps hold a value per fixture; a cell falls back to its fixture's),
/// then its fixture type's, else the step's shared one.
pub fn step_value(
    p: &Phaser,
    s: &crate::model::PhaserStep,
    attr: &Attribute,
    rel: bool,
    unit: Option<UnitKey>,
) -> Option<f32> {
    layer_of_unit(p, s, attr, rel, unit)
}

fn layer_of_unit(
    p: &Phaser,
    s: &crate::model::PhaserStep,
    attr: &Attribute,
    rel: bool,
    unit: Option<UnitKey>,
) -> Option<f32> {
    if !rel && p.mode != PhaserMode::Relative {
        if let Some(u) = unit {
            let own = s
                .fixtures
                .get(&u.id)
                .and_then(|v| v.get(attr))
                .or_else(|| s.fixtures.get(&u.id.main()).and_then(|v| v.get(attr)))
                .or_else(|| s.types.get(u.ty).and_then(|v| v.get(attr)));
            if let Some(v) = own {
                return Some(*v);
            }
        }
    }
    let own_rel = p.mode == PhaserMode::Relative;
    if rel {
        s.relative.get(attr).copied().or_else(|| {
            if own_rel {
                s.values.get(attr).copied()
            } else {
                None
            }
        })
    } else if own_rel {
        None
    } else {
        s.values.get(attr).copied()
    }
}

/// Phase spread (from, to) in degrees for `attr`: its own layer's, else
/// the phaser's.
pub fn phase_range(p: &Phaser, attr: &Attribute) -> (f32, f32) {
    let l = p.layers.get(attr);
    (
        l.and_then(|l| l.phase_from).unwrap_or(p.phase_from),
        l.and_then(|l| l.phase_to).unwrap_or(p.phase_to),
    )
}

/// True if `attr` runs at its own speed (a separate clock).
pub fn own_speed(p: &Phaser, attr: &Attribute) -> bool {
    p.layers.get(attr).and_then(|l| l.bpm).is_some()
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
    slot_position_at(p, t * rate(p, speed), i, n)
}

/// Cycle position 0..1 of spread slot `i` of `n` when the phaser has run
/// `cycles` cycles (see `EngineState::phaser_cycles`).
pub fn slot_position_at(p: &Phaser, cycles: f64, i: usize, n: usize) -> f32 {
    position_at((p.phase_from, p.phase_to), cycles, i, n)
}

/// Like [`slot_position_at`] with a phase range (from, to) in degrees.
pub fn position_at(range: (f32, f32), cycles: f64, i: usize, n: usize) -> f32 {
    let (from, to) = range;
    let spread = if n == 0 {
        0.0
    } else {
        (to - from) as f64 * i as f64 / n as f64
    };
    let phase = (from as f64 + spread) / 360.0;
    (cycles + phase).rem_euclid(1.0) as f32
}

/// Cycles per second at speed multiplier `speed` (MA3: Speed in beats per
/// minute, one cycle = [`Phaser::cycle_beats`] beats).
pub fn rate(p: &Phaser, speed: f32) -> f64 {
    rate_bpm(p, p.bpm, speed)
}

/// Cycles per second of `attr` (its own speed layer, else the phaser's).
pub fn attr_rate(p: &Phaser, attr: &Attribute, speed: f32) -> f64 {
    let bpm = p.layers.get(attr).and_then(|l| l.bpm).unwrap_or(p.bpm);
    rate_bpm(p, bpm, speed)
}

pub fn rate_bpm(p: &Phaser, bpm: f32, speed: f32) -> f64 {
    let beats = p.cycle_beats();
    if beats <= 0.0 {
        return 0.0;
    }
    bpm.max(0.0) as f64 / 60.0 / beats as f64 * speed as f64
}

/// When each step runs in the cycle (start, duration; 0..1), MA3 style:
/// a step lasts its Width in beats, steps follow each other, and the cycle
/// is Measure beats (else all widths). Steps that end early leave a rest;
/// steps past the measure are cut.
pub fn timeline(p: &Phaser) -> (Vec<f32>, Vec<f32>) {
    let beats = p.cycle_beats();
    let n = p.steps.len();
    let mut s = Vec::with_capacity(n);
    let mut d = Vec::with_capacity(n);
    let mut at = 0.0;
    for i in 0..n {
        let w = p.step_width(i);
        if beats > 0.0 {
            s.push((at / beats).min(1.0));
            d.push((w / beats).min((1.0 - at / beats).max(0.0)));
        } else {
            s.push(i as f32 / n as f32);
            d.push(0.0);
        }
        at += w;
    }
    (s, d)
}

/// [`timeline`] for one attribute: its own step widths (MA3 Width per
/// attribute) where it has any. Without a Measure they are scaled to the
/// phaser's cycle, so the attribute keeps the phaser's speed.
pub fn timeline_of(p: &Phaser, attr: &Attribute) -> (Vec<f32>, Vec<f32>) {
    if !p.steps.iter().any(|s| s.widths.contains_key(attr)) {
        return timeline(p);
    }
    let beats = p.cycle_beats();
    let ws: Vec<f32> = (0..p.steps.len())
        .map(|i| {
            p.steps[i]
                .widths
                .get(attr)
                .copied()
                .unwrap_or_else(|| p.step_width(i))
                .max(0.0)
        })
        .collect();
    let sum: f32 = ws.iter().sum();
    let k = if p.measure.is_none() && sum > 0.0 {
        beats / sum
    } else {
        1.0
    };
    let n = ws.len();
    let mut s = Vec::with_capacity(n);
    let mut d = Vec::with_capacity(n);
    let mut at = 0.0;
    for (i, w) in ws.iter().enumerate() {
        let w = w * k;
        if beats > 0.0 {
            s.push((at / beats).min(1.0));
            d.push((w / beats).min((1.0 - at / beats).max(0.0)));
        } else {
            s.push(i as f32 / n as f32);
            d.push(0.0);
        }
        at += w;
    }
    (s, d)
}

/// Start of every step in the cycle (0..1).
pub fn step_starts(p: &Phaser) -> Vec<f32> {
    timeline(p).0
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

/// Cubic Hermite from `a` to `b` with end slopes `m0`, `m1` (per unit `u`).
pub fn hermite(a: f32, b: f32, m0: f32, m1: f32, u: f32) -> f32 {
    let (u2, u3) = (u * u, u * u * u);
    (2.0 * u3 - 3.0 * u2 + 1.0) * a
        + (u3 - 2.0 * u2 + u) * m0
        + (-2.0 * u3 + 3.0 * u2) * b
        + (u3 - u2) * m1
}

/// Turns a relative phaser into an absolute one holding the same motion
/// as its relative layer (MA3: a step holds an absolute and a relative
/// layer), so absolute values can join it. Output is unchanged.
pub fn to_layered(p: &mut Phaser) {
    if p.mode != PhaserMode::Relative {
        return;
    }
    for s in &mut p.steps {
        let vals = std::mem::take(&mut s.values);
        for (a, v) in vals {
            s.relative.entry(a).or_insert(v);
        }
        let free = std::mem::take(&mut s.free);
        for (a, h) in free {
            s.free_rel.entry(a).or_insert(h);
        }
        s.fixtures.clear();
        s.types.clear();
    }
    p.mode = PhaserMode::Absolute;
}

/// True if layer `rel` of `p` is kept in the steps' `relative` map, i.e.
/// its Free handles are in `free_rel`. A relative phaser keeps its own
/// layer in `values`/`free`.
fn rel_layer(p: &Phaser, rel: bool) -> bool {
    rel && p.mode != PhaserMode::Relative
}

/// Phase of spread slot `i` of `n` in turns (0..1 not wrapped).
pub fn phase_turns(range: (f32, f32), i: usize, n: usize) -> f64 {
    let (from, to) = range;
    let spread = if n == 0 {
        0.0
    } else {
        (to - from) as f64 * i as f64 / n as f64
    };
    (from as f64 + spread) / 360.0
}

/// Cycle position 0..1 of a unit with phase `phase` (turns) when the
/// phaser has run `cycles` cycles, after Direction and NShot. `shot`
/// = cycles counted since the line started (needed for NShot; `None`
/// loops). `None` = NShot is over for this unit and the phaser lets go of
/// it (no Stay).
pub fn place(p: &Phaser, cycles: f64, phase: f64, shot: Option<f64>) -> Option<f32> {
    let c = if let (Some(n), Some(run)) = (p.nshot.filter(|n| *n > 0.0), shot) {
        // Every unit runs its own N cycles from step 1. A unit ahead by
        // `phase` in the loop starts that much short of a full cycle
        // later, so a one-shot wave runs across the fixtures in the same
        // order as the looping one. Until its turn it waits on step 1.
        let n = n as f64;
        let delay = (1.0 - phase.rem_euclid(1.0)).rem_euclid(1.0);
        let own = run - delay;
        if own < 0.0 {
            0.0
        } else if own >= n {
            if !p.stay {
                return None;
            }
            // Hold just before the end, on the last value reached.
            n - 1e-6
        } else {
            own
        }
    } else {
        cycles + phase
    };
    let x = c.rem_euclid(1.0) as f32;
    Some(match p.direction {
        PhaserDirection::Forward => x,
        PhaserDirection::Backward => (1.0 - x).rem_euclid(1.0),
        PhaserDirection::Alternate => {
            // There and back over the steps, without the wrap from the last
            // step to the first: 1-2-3-2-1.
            // The last step holds half its dwell on the way out and half
            // on the way back, so every step gets the same time.
            let (starts, durs) = timeline(p);
            let n = starts.len();
            let span = if n == 0 {
                1.0
            } else {
                let tr = p.steps[n - 1]
                    .transition
                    .unwrap_or(p.transition)
                    .clamp(0.0, 1.0);
                starts[n - 1] + durs[n - 1] * (1.0 - tr) / 2.0
            };
            if x < 0.5 {
                2.0 * x * span
            } else {
                (2.0 - 2.0 * x) * span
            }
        }
    })
}

/// Value of one attribute at cycle position `x` (0..1) in the phaser's
/// own layer (absolute, or relative for a relative phaser), Size applied.
/// `None` if no step sets the attribute there.
pub fn value(p: &Phaser, attr: &Attribute, x: f32) -> Option<f32> {
    layer_value(p, attr, x, p.mode == PhaserMode::Relative)
}

/// Value of one attribute at `x` in the absolute (`rel` false) or
/// relative layer, Size applied. `None` if that layer has no value for it.
pub fn layer_value(p: &Phaser, attr: &Attribute, x: f32, rel: bool) -> Option<f32> {
    unit_layer_value(p, attr, x, rel, None)
}

/// [`layer_value`] for one unit, with its own per-fixture step values.
pub fn unit_layer_value(
    p: &Phaser,
    attr: &Attribute,
    x: f32,
    rel: bool,
    unit: Option<UnitKey>,
) -> Option<f32> {
    let n = p.steps.len();
    let first = p
        .steps
        .iter()
        .find_map(|s| layer_of_unit(p, s, attr, rel, unit))?;
    // Fill gaps: a step without an absolute value keeps the previous
    // step's value; a step without a relative value adds nothing (a
    // relative value is an offset, so none = 0, like MA3's relative layer:
    // Rel -50 % on step 1 must not pull step 2 down too).
    let mut vals = Vec::with_capacity(n);
    let mut last = first;
    for s in &p.steps {
        match layer_of_unit(p, s, attr, rel, unit) {
            Some(v) => last = v,
            None if rel => last = 0.0,
            None => {}
        }
        vals.push(last);
    }

    let x = x.rem_euclid(1.0);
    let (starts, durs) = timeline_of(p, attr);
    // Steps that fill the cycle can add up a hair short of 1 in f32: no
    // rest then (it would flash intensity to 0 for a frame).
    let end = starts[n - 1] + durs[n - 1];
    if end < 1.0 - 1e-4 && x >= end {
        // After the last step (a rest before the measure ends): intensity
        // is off, other attributes rest where the cycle ends, at step 1.
        let v = if attr.is_intensity() && !rel {
            0.0
        } else {
            vals[0]
        };
        return Some(sized(p, attr, &vals, v, rel));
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
        let accel = step.ease.get(attr).map(|e| e[0]).unwrap_or(step.accel);
        let decel = next.ease.get(attr).map(|e| e[1]).unwrap_or(next.decel);
        let own = |s: &'_ crate::model::PhaserStep| {
            if rel_layer(p, rel) {
                s.free_rel.get(attr)
            } else {
                s.free.get(attr)
            }
            .copied()
        };
        // Hermite end slopes: proportional (scaled by the step's change)
        // or Free (the handle's own offset, MA3 Free spline).
        let d = b - a;
        let m0 = match own(step) {
            Some([out, _]) => d + 3.0 * out,
            None => (1.0 + accel.clamp(-1.0, 2.0)) * d,
        };
        let m1 = match own(next) {
            Some([_, inn]) => d - 3.0 * inn,
            None => (1.0 + decel.clamp(-1.0, 2.0)) * d,
        };
        hermite(a, b, m0, m1, u)
    } else {
        a
    };
    Some(sized(p, attr, &vals, v, rel))
}

/// The cycle position a frame should show for `attr`, given where the
/// cycle was at the previous frame (`before`) and is now (`now`), `span`
/// cycles apart. Point-sampling a fast phaser at the output rate (30 Hz
/// default, 44 at most for full DMX universes) catches its peaks at a different place each cycle: a
/// peak narrower than a frame comes out at 100 % in one cycle and 70 % in
/// the next. So if the curve turned (reached a step's value as a peak or
/// dip, or dropped into the rest) since the last frame, this frame shows
/// that turning point. If there were several, the last one passed whose
/// value differs from the last frame's (else simply the last one). The
/// frame is still sent on time; only what it shows moves back by less
/// than a frame. Returns `now` when nothing turned, for Alternate, and
/// when a whole cycle passed in one frame (nothing sensible to show).
pub fn catch_extreme(
    p: &Phaser,
    attr: &Attribute,
    unit: Option<UnitKey>,
    before: f32,
    now: f32,
    span: f64,
) -> f32 {
    if !(span > 0.0 && span < 1.0) || p.steps.is_empty() {
        return now;
    }
    let travelled = match p.direction {
        PhaserDirection::Forward => (now - before).rem_euclid(1.0),
        PhaserDirection::Backward => (before - now).rem_euclid(1.0),
        PhaserDirection::Alternate => return now,
    };
    if travelled <= 0.0 {
        return now;
    }
    // Passed since the last frame, the last one passed first.
    let mut passed: Vec<(f32, f32)> = turning_points(p, attr, unit)
        .into_iter()
        .filter_map(|s| {
            let back = match p.direction {
                PhaserDirection::Backward => (s - now).rem_euclid(1.0),
                _ => (now - s).rem_euclid(1.0),
            };
            (back < travelled).then_some((back, s))
        })
        .collect();
    passed.sort_by(|a, b| a.0.total_cmp(&b.0));
    if passed.len() > 1 {
        // A flash shorter than a frame: one frame passed both its peak and
        // the drop after it. Show the turn that differs from where the
        // last frame was, so the flash still gets its frame (what a dot2
        // does: every flash at least one frame, Moriz 22 Dec, 560 BPM at
        // 25 % lost a flash in five).
        let rel = turning_rel(p, attr, unit);
        let at = |x: f32| unit_layer_value(p, attr, x, rel, unit);
        let was = at(before);
        if let Some(&(_, s)) = passed
            .iter()
            .find(|(_, s)| matches!((at(*s), was), (Some(v), Some(w)) if (v - w).abs() > 1e-6))
        {
            return s;
        }
    }
    passed.first().map(|&(_, s)| s).unwrap_or(now)
}

/// Which layer [`turning_points`] reads: the relative one only when no
/// step has an absolute value for `attr`.
fn turning_rel(p: &Phaser, attr: &Attribute, unit: Option<UnitKey>) -> bool {
    !p.steps
        .iter()
        .any(|s| layer_of_unit(p, s, attr, false, unit).is_some())
}

/// Cycle positions (0..1) where `attr`'s curve turns: a step whose value
/// is a peak or a dip against its neighbours, and the start of a rest
/// whose value differs from the cycle around it. Uses the absolute layer
/// when the phaser has one for the attribute, else the relative layer.
fn turning_points(p: &Phaser, attr: &Attribute, unit: Option<UnitKey>) -> Vec<f32> {
    let rel = turning_rel(p, attr, unit);
    let Some(first) = p
        .steps
        .iter()
        .find_map(|s| layer_of_unit(p, s, attr, rel, unit))
    else {
        return Vec::new();
    };
    let mut vals = Vec::with_capacity(p.steps.len());
    let mut last = first;
    for s in &p.steps {
        if let Some(v) = layer_of_unit(p, s, attr, rel, unit) {
            last = v;
        }
        vals.push(last);
    }
    let n = vals.len();
    let (starts, durs) = timeline_of(p, attr);
    let end = starts[n - 1] + durs[n - 1];
    let rest = (end < 1.0 - 1e-4).then(|| {
        if attr.is_intensity() && !rel {
            0.0
        } else {
            vals[0]
        }
    });
    let mut out = Vec::new();
    for i in 0..n {
        if durs[i] <= 0.0 {
            continue;
        }
        let v = vals[i];
        let prev = match (i, rest) {
            (0, Some(r)) => r,
            _ => vals[(i + n - 1) % n],
        };
        let next = vals[(i + 1) % n];
        if (v > prev && v >= next) || (v < prev && v <= next) {
            out.push(starts[i]);
        }
    }
    if let Some(r) = rest {
        if (r - vals[0]).abs() > 1e-6 {
            out.push(end);
        }
    }
    out
}

/// Step 1's value of `attr` in the absolute layer: what MA3 Stomp keeps.
pub fn first_absolute(p: &Phaser, attr: &Attribute) -> Option<f32> {
    p.steps.iter().find_map(|s| layer_of(p, s, attr, false))
}

/// [`first_absolute`] for one unit (its own step values first).
pub fn unit_first_absolute(p: &Phaser, attr: &Attribute, unit: UnitKey) -> Option<f32> {
    p.steps
        .iter()
        .find_map(|s| layer_of_unit(p, s, attr, false, Some(unit)))
}

fn sized(p: &Phaser, attr: &Attribute, vals: &[f32], v: f32, rel: bool) -> f32 {
    let size = p.size.max(0.0);
    if size == 1.0 {
        return v;
    }
    if attr.is_intensity() || rel {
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
        // One cycle per beat; `width` = share of it the steps fill.
        p.measure = Some(1.0);
        p.width = width / steps.len() as f32;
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
        pan.width = 0.25; // two steps of a quarter beat in a one-beat measure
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
    fn step_widths_move_steps_in_time() {
        let mut p = phaser(&[1.0, 0.0], 0.0, 1.0);
        p.steps[0].width = Some(0.75); // step 1 takes 75 % of the cycle
        p.steps[1].width = Some(0.25);
        let d = Attribute::Dimmer;
        assert_eq!(step_starts(&p), vec![0.0, 0.75]);
        approx(value(&p, &d, 0.7).unwrap(), 1.0);
        approx(value(&p, &d, 0.8).unwrap(), 0.0);
    }

    #[test]
    fn per_step_width_and_transition_override() {
        let mut p = phaser(&[1.0, 1.0], 0.0, 1.0);
        p.steps[1].width = Some(0.25); // half of its half-beat share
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
        assert_eq!(p.width, None);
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
