//! MA3 Shapes (2.4): pool objects that hold how values move between the
//! steps of a phaser (per step Width, Transition, Accel, Decel; optionally
//! speed, phase, Measure, NShot, Direction). A phaser linked to a shape
//! takes those per-step values from it, except the ones set in the phaser
//! itself (`PhaserStep::own`, plus per-attribute Accel/Decel and Free
//! handles). The shape's values are written into the steps (so the render
//! and every reader see plain numbers) and written again whenever the
//! shape or the phaser changes ([`Show::reshape_all`]).

use crate::attribute::Attribute;
use crate::model::{Phaser, PhaserDirection, PhaserStep, Show, StepField};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type ShapeId = u32;

/// One step of a shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShapeStep {
    /// Beats (MA3 Width, 1 = 100 %).
    pub width: f32,
    pub transition: f32,
    pub accel: f32,
    pub decel: f32,
    /// Absolute value per attribute at this step, for a shape that brings its
    /// own values; empty in both layers = curve only. Copied into the phaser
    /// when the shape is called.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<Attribute, f32>,
    /// Relative value per attribute, on top of `values` or, without them, of
    /// where the fixtures stand (Circle, Figure 8).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub relative: BTreeMap<Attribute, f32>,
    /// Accel / Decel per attribute that go with `values`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ease: BTreeMap<Attribute, [f32; 2]>,
}

/// MA3 Shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub id: ShapeId,
    pub name: String,
    pub steps: Vec<ShapeStep>,
    /// Attributes the shape is for; empty = generic (any attribute).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<crate::attribute::Attribute>,
    /// Optional parts, copied into a phaser when it links to the shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<(f32, f32)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nshot: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<PhaserDirection>,
    /// Each attribute eased like a sine: a step where the attribute turns
    /// round arrives and leaves slowly, a step it passes through mid-swing
    /// keeps going at a sine's speed. What makes Circle P/T round (a shape
    /// alone has one Accel/Decel per step, which on Pan + Tilt draws a
    /// diamond).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sine: bool,
}

/// MA3 curve presets of a shape step: (name, accel, decel, transition).
pub const CURVES: [(&str, f32, f32, f32); 6] = [
    ("Linear", 0.0, 0.0, 1.0),
    ("Ease in + out", -1.0, -1.0, 1.0),
    ("Ease in", -1.0, 0.0, 1.0),
    ("Ease out", 0.0, -1.0, 1.0),
    ("Snap", 0.0, 0.0, 0.0),
    ("Swing", -1.0, 2.0, 1.0),
];

fn st(width: f32, transition: f32, accel: f32, decel: f32) -> ShapeStep {
    ShapeStep {
        width,
        transition,
        accel,
        decel,
        values: BTreeMap::new(),
        relative: BTreeMap::new(),
        ease: BTreeMap::new(),
    }
}

/// Steps on Pan / Tilt: (pan, tilt, pan ease, tilt ease) per step.
fn pan_tilt(id: ShapeId, name: &str, soft: f32, pts: &[(f32, f32, [f32; 2], [f32; 2])]) -> Shape {
    let steps = pts
        .iter()
        .map(|&(p, t, pe, te)| ShapeStep {
            relative: BTreeMap::from([(Attribute::Pan, p), (Attribute::Tilt, t)]),
            ease: BTreeMap::from([(Attribute::Pan, pe), (Attribute::Tilt, te)]),
            ..st(1.0, 1.0, soft, soft)
        })
        .collect();
    Shape {
        attributes: vec![Attribute::Pan, Attribute::Tilt],
        ..shape(id, name, steps)
    }
}

fn shape(id: ShapeId, name: &str, steps: Vec<ShapeStep>) -> Shape {
    Shape {
        id,
        name: name.into(),
        steps,
        attributes: vec![],
        bpm: None,
        phase: None,
        measure: None,
        nshot: None,
        direction: None,
        sine: false,
    }
}

/// A dimmer sine whose low step sits `below` under 0: the output stays dark
/// there, so each pulse is shorter than a plain sine's.
fn short_sine(id: ShapeId, name: &str, below: f32) -> Shape {
    let step = |v, rel| ShapeStep {
        values: BTreeMap::from([(Attribute::Dimmer, v)]),
        relative: BTreeMap::from([(Attribute::Dimmer, rel)]),
        ..st(1.0, 1.0, -1.0, -1.0)
    };
    Shape {
        attributes: vec![Attribute::Dimmer],
        ..shape(id, name, vec![step(0.0, -below), step(1.0, 0.0)])
    }
}

/// The shapes a new show starts with (MA3 ships predefined ones too).
pub fn builtin_shapes() -> Vec<Shape> {
    use crate::model::SINE_EASE as S;
    let (go, turn) = ([S, S], [-1.0, -1.0]);
    let r = 0.1;
    let circle = pan_tilt(
        12,
        "Circle",
        -1.0,
        &[
            (0.0, r, go, turn),
            (r, 0.0, turn, go),
            (0.0, -r, go, turn),
            (-r, 0.0, turn, go),
        ],
    );
    let (d, o, i) = (
        r * std::f32::consts::FRAC_1_SQRT_2,
        [0.8961, -0.2146],
        [-0.2146, 0.8961],
    );
    let (mid, h) = ([0.1107, 0.1107], r / 2.0);
    let eight = pan_tilt(
        13,
        "Figure 8",
        -1.0,
        &[
            (0.0, 0.0, mid, go),
            (d, h, o, turn),
            (r, 0.0, turn, go),
            (d, -h, i, turn),
            (0.0, 0.0, mid, go),
            (-d, h, o, turn),
            (-r, 0.0, turn, go),
            (-d, -h, i, turn),
        ],
    );
    let lin = [0.0, 0.0];
    let square = pan_tilt(
        14,
        "Rectangle",
        0.0,
        &[
            (-r, r, lin, lin),
            (r, r, lin, lin),
            (r, -r, lin, lin),
            (-r, -r, lin, lin),
        ],
    );
    let random = shape(15, "Random", vec![st(1.0, 1.0, -1.0, -1.0); 8]);
    let mut bounce = shape(
        10,
        "Bounce",
        vec![st(1.0, 1.0, -1.0, 2.0), st(1.0, 1.0, 2.0, -1.0)],
    );
    bounce.direction = Some(PhaserDirection::Forward);
    vec![
        shape(1, "Linear", vec![st(1.0, 1.0, 0.0, 0.0); 2]),
        shape(2, "Sine", vec![st(1.0, 1.0, -1.0, -1.0); 2]),
        shape(3, "Ease in", vec![st(1.0, 1.0, -1.0, 0.0); 2]),
        shape(4, "Ease out", vec![st(1.0, 1.0, 0.0, -1.0); 2]),
        shape(5, "Snap", vec![st(1.0, 0.0, 0.0, 0.0); 2]),
        shape(6, "Swing", vec![st(1.0, 1.0, -1.0, 2.0); 2]),
        // Up over the whole cycle, then straight back down.
        shape(
            7,
            "Saw up",
            vec![st(1.0, 1.0, 0.0, 0.0), st(0.0, 1.0, 0.0, 0.0)],
        ),
        shape(
            8,
            "Saw down",
            vec![st(0.0, 1.0, 0.0, 0.0), st(1.0, 1.0, 0.0, 0.0)],
        ),
        shape(
            9,
            "Pulse 20 %",
            vec![st(0.4, 0.0, 0.0, 0.0), st(1.6, 0.0, 0.0, 0.0)],
        ),
        bounce,
        shape(
            11,
            "Ramp hold",
            vec![st(1.0, 0.6, 0.0, -1.0), st(1.0, 0.0, 0.0, 0.0)],
        ),
        circle,
        eight,
        square,
        random,
        short_sine(16, "Sine -50", 0.5),
        short_sine(17, "Sine -100", 1.0),
    ]
}

/// Writes the shape's per-step values into the steps that don't set them
/// themselves. Step `i` takes shape step `i % len`.
pub fn apply_shape(p: &mut Phaser, s: &Shape) {
    if s.steps.is_empty() {
        return;
    }
    for (i, step) in p.steps.iter_mut().enumerate() {
        fill(step, &s.steps[i % s.steps.len()]);
    }
    if s.sine {
        sine_ease(p);
    }
}

/// Per-attribute Accel/Decel that make every attribute a sine through its
/// step values (see [`Shape::sine`]). Hand-set ones stay.
fn sine_ease(p: &mut Phaser) {
    use crate::model::SINE_EASE;
    let n = p.steps.len();
    if n < 3 {
        return;
    }
    for attr in crate::phaser::attributes(p) {
        let vals: Vec<Option<f32>> = p
            .steps
            .iter()
            .map(|s| s.values.get(&attr).or(s.relative.get(&attr)).copied())
            .collect();
        for i in 0..n {
            let (Some(prev), Some(v), Some(next)) =
                (vals[(i + n - 1) % n], vals[i], vals[(i + 1) % n])
            else {
                continue;
            };
            let step = &mut p.steps[i];
            if step.own.contains(&StepField::Accel) || step.own.contains(&StepField::Decel) {
                continue;
            }
            // Passing through (on the way from prev to next): fast; a
            // turning point or a hold: slow.
            let e = if (v - prev) * (next - v) > 0.0 {
                SINE_EASE
            } else {
                -1.0
            };
            step.ease.entry(attr.clone()).or_insert([e, e]);
        }
    }
}

fn fill(step: &mut PhaserStep, ss: &ShapeStep) {
    if !step.own.contains(&StepField::Width) {
        step.width = Some(ss.width.max(0.0));
    }
    if !step.own.contains(&StepField::Transition) {
        step.transition = Some(ss.transition.clamp(0.0, 1.0));
    }
    if !step.own.contains(&StepField::Accel) {
        step.accel = ss.accel.clamp(-1.0, 2.0);
    }
    if !step.own.contains(&StepField::Decel) {
        step.decel = ss.decel.clamp(-1.0, 2.0);
    }
}

/// MA3: calling a shape links the phaser to it and replaces the curves set
/// by hand (own values, per-attribute Accel/Decel, Free handles). The
/// shape's optional parts (speed, phase, Measure, NShot, Direction) are
/// copied in once.
pub fn link_shape(p: &mut Phaser, s: &Shape) {
    p.shape = Some(s.id);
    for step in &mut p.steps {
        step.own.clear();
        step.ease.clear();
        step.free.clear();
        step.free_rel.clear();
    }
    if let Some(b) = s.bpm {
        p.bpm = b;
    }
    if let Some((f, t)) = s.phase {
        p.phase_from = f;
        p.phase_to = t;
    }
    if s.measure.is_some() {
        p.measure = s.measure;
    }
    if s.nshot.is_some() {
        p.nshot = s.nshot;
    }
    if let Some(d) = s.direction {
        p.direction = d;
    }
    apply_shape(p, s);
}

/// Unlinks: the steps keep the values they have now, as their own.
pub fn unlink_shape(p: &mut Phaser) {
    p.shape = None;
    for step in &mut p.steps {
        step.own.clear();
    }
}

/// A shape made from a phaser's steps (MA3 Store Shape).
pub fn shape_from(p: &Phaser, id: ShapeId, name: &str) -> Shape {
    let steps = (0..p.steps.len())
        .map(|i| {
            let s = &p.steps[i];
            st(
                p.step_width(i),
                s.transition.unwrap_or(p.transition),
                s.accel,
                s.decel,
            )
        })
        .collect();
    shape(id, name, steps)
}

impl Show {
    pub fn shape(&self, id: ShapeId) -> Option<&Shape> {
        self.shapes.iter().find(|s| s.id == id)
    }

    /// Brings a phaser in line with its shape (a missing shape unlinks it).
    pub fn reshape(&self, p: &mut Phaser) {
        let Some(id) = p.shape else { return };
        match self.shape(id) {
            Some(s) => apply_shape(p, s),
            None => unlink_shape(p),
        }
    }

    /// Every phaser in presets and cues follows its shape again.
    pub fn reshape_all(&mut self) {
        let shapes = std::mem::take(&mut self.shapes);
        let fix = |p: &mut Phaser| {
            let Some(id) = p.shape else { return };
            match shapes.iter().find(|s| s.id == id) {
                Some(s) => apply_shape(p, s),
                None => unlink_shape(p),
            }
        };
        for pr in &mut self.presets {
            fix(&mut pr.content);
        }
        for seq in &mut self.sequences {
            for c in &mut seq.cues {
                for l in &mut c.lines {
                    if let crate::model::LineContent::Phaser(p) = &mut l.content {
                        fix(p);
                    }
                }
            }
        }
        self.shapes = shapes;
    }
}
