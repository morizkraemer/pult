//! MA3 DMX curves (Patch > DMX Curves): how an attribute's value becomes
//! DMX on output. A show holds a pool of curves; a curve is assigned per
//! attribute on a fixture type's mode (MA3 Fixture Type > DMXModes "DMX
//! Curve", for all fixtures of the type) or per fixture (MA3 Parameter
//! List "DMX Curve", wins over the type). Curves act on output only:
//! programmer, cues, presets and encoders keep their values, like Invert
//! Pan.
//!
//! This is the console's own curve, not a curve a fixture offers on one of
//! its channels (Remus ch9 "Dimmer curve" is just a channel value).

use crate::attribute::Attribute;
use crate::model::{Fixture, Mode};
use serde::{Deserialize, Serialize};

pub type DmxCurveId = u32;

/// Built-in curve ids (seeded into every show, editable like the rest).
pub const LINEAR: DmxCurveId = 1;
pub const SQUARE: DmxCurveId = 2;
pub const INVERSE_SQUARE: DmxCurveId = 3;
pub const S_CURVE: DmxCurveId = 4;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum CurveShape {
    /// out = in.
    Linear,
    /// out = in²: more fader travel at the low end (square law).
    Square,
    /// out = √in: brighter early, more travel at the top.
    InverseSquare,
    /// Smoothstep: soft at both ends.
    SCurve,
    /// MA3 Custom: points `[in, out]` (0..=1), joined by straight lines.
    /// Below the first point the first out holds, above the last the last.
    Points { points: Vec<[f32; 2]> },
}

impl CurveShape {
    fn eval(&self, x: f32) -> f32 {
        match self {
            CurveShape::Linear => x,
            CurveShape::Square => x * x,
            CurveShape::InverseSquare => x.sqrt(),
            CurveShape::SCurve => x * x * (3.0 - 2.0 * x),
            CurveShape::Points { points } => eval_points(points, x),
        }
    }
}

fn eval_points(points: &[[f32; 2]], x: f32) -> f32 {
    let Some(first) = points.first() else {
        return x;
    };
    if x <= first[0] {
        return first[1];
    }
    for w in points.windows(2) {
        let ([x0, y0], [x1, y1]) = (w[0], w[1]);
        if x <= x1 {
            if x1 <= x0 {
                return y1;
            }
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0);
        }
    }
    points[points.len() - 1][1]
}

/// One curve of the show's DMX curve pool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DmxCurve {
    pub id: DmxCurveId,
    pub name: String,
    pub shape: CurveShape,
    /// MA3 MinMax: the shape is scaled into `min..=max` of the DMX range.
    /// A dimmer that cuts out low gets a `min` at its first visible step.
    #[serde(default)]
    pub min: f32,
    #[serde(default = "one")]
    pub max: f32,
    /// In 0 always gives out 0, whatever `min` says (a dimmer at 0 stays
    /// dark). Off for limits on Pan/Tilt, where 0 must land on `min`.
    #[serde(default = "yes")]
    pub zero_off: bool,
}

fn one() -> f32 {
    1.0
}
fn yes() -> bool {
    true
}

impl DmxCurve {
    pub fn new(id: DmxCurveId, name: &str, shape: CurveShape) -> DmxCurve {
        DmxCurve {
            id,
            name: name.into(),
            shape,
            min: 0.0,
            max: 1.0,
            zero_off: true,
        }
    }

    /// Output (0..=1) for an attribute value (0..=1).
    pub fn apply(&self, v: f32) -> f32 {
        let x = v.clamp(0.0, 1.0);
        if x <= 0.0 && self.zero_off {
            return 0.0;
        }
        let y = self.shape.eval(x).clamp(0.0, 1.0);
        (self.min + (self.max - self.min) * y).clamp(0.0, 1.0)
    }

    /// Output never goes down as input goes up (MA3 shows the name red
    /// otherwise).
    pub fn is_monotonic(&self) -> bool {
        let mut last = self.apply(0.0);
        for i in 1..=256 {
            let y = self.apply(i as f32 / 256.0);
            if y + 1e-6 < last {
                return false;
            }
            last = y;
        }
        true
    }

    /// Keeps values in range and points sorted.
    pub fn sanitize(&mut self) {
        let fix = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        self.min = fix(self.min);
        self.max = if self.max.is_finite() {
            self.max.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if let CurveShape::Points { points } = &mut self.shape {
            for p in points.iter_mut() {
                *p = [fix(p[0]), fix(p[1])];
            }
            points.sort_by(|a, b| a[0].total_cmp(&b[0]));
        }
    }
}

pub fn builtin_dmx_curves() -> Vec<DmxCurve> {
    vec![
        DmxCurve::new(LINEAR, "Linear", CurveShape::Linear),
        DmxCurve::new(SQUARE, "Square", CurveShape::Square),
        DmxCurve::new(INVERSE_SQUARE, "Inverse square", CurveShape::InverseSquare),
        DmxCurve::new(S_CURVE, "S-curve", CurveShape::SCurve),
    ]
}

/// The curve id that applies to one attribute of a fixture: the fixture's
/// own (MA3 Parameter List), else its mode's (fixture type), else none.
pub fn curve_for(fixture: &Fixture, mode: &Mode, a: &Attribute) -> Option<DmxCurveId> {
    fixture
        .dmx_curves
        .get(a)
        .or_else(|| mode.dmx_curves.get(a))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets() {
        let c = builtin_dmx_curves();
        assert_eq!(c[0].apply(0.5), 0.5);
        assert_eq!(c[1].apply(0.5), 0.25);
        assert!((c[2].apply(0.25) - 0.5).abs() < 1e-6);
        assert_eq!(c[3].apply(0.5), 0.5);
        assert!(c[3].apply(0.1) < 0.1);
        for k in &c {
            assert_eq!(k.apply(0.0), 0.0);
            assert_eq!(k.apply(1.0), 1.0);
            assert!(k.is_monotonic());
        }
    }

    #[test]
    fn min_max_keeps_zero_dark() {
        let mut c = DmxCurve::new(9, "MH368", CurveShape::Linear);
        c.min = 0.1;
        assert_eq!(c.apply(0.0), 0.0);
        assert!((c.apply(0.01) - 0.109).abs() < 1e-4);
        assert_eq!(c.apply(1.0), 1.0);
        c.zero_off = false;
        assert!((c.apply(0.0) - 0.1).abs() < 1e-6);
    }

    #[test]
    fn points() {
        let mut c = DmxCurve::new(
            9,
            "Switch",
            CurveShape::Points {
                points: vec![[0.8, 1.0], [0.7, 0.0]],
            },
        );
        c.sanitize();
        assert_eq!(c.apply(0.5), 0.0);
        assert!((c.apply(0.75) - 0.5).abs() < 1e-5);
        assert_eq!(c.apply(0.9), 1.0);
        let down = DmxCurve::new(
            9,
            "Down",
            CurveShape::Points {
                points: vec![[0.0, 0.0], [0.5, 1.0], [1.0, 0.5]],
            },
        );
        assert!(!down.is_monotonic());
    }
}
