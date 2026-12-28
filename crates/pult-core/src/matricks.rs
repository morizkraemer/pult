//! MAtricks, as on MA3: how the selection is split up for stepping (Next /
//! Prev), fans (`At 0 Thru 100`), Align on the encoders, and the MAtricks
//! layers (Fade, Delay, Speed, Phase spread From -> To). Pure functions over
//! selection-grid cells, so the UI can mirror them (ui/src/lib/mx.ts).
//!
//! Every selected fixture has a cell in the selection grid (x, y, z); by
//! default the selection is one row, x = selection order. MA3 works on the
//! three grid axes at once, each with its own settings:
//! 1. Width folds an axis into the next one (XWidth 3: columns of three,
//!    every further three go to the next Y row; YWidth folds Y into Z).
//! 2. Per axis, fixtures on the same grid line form one line, ordered by
//!    the coordinate; Shuffle (seed) reorders the lines, Shift rotates them.
//! 3. Block b: b neighbouring lines act as one unit. Next / Prev step
//!    through the units of an axis (the X step is the programmer's
//!    Next / Prev; Y and Z keep their own step here).
//! 4. Group g restarts the fan every g units, Wings w mirrors it w times:
//!    that gives each fixture a fan position 0..1 per axis.
//! 5. Layers: each axis with Fade (Delay, Speed, Phase) From/To adds
//!    From + (To - From) * position for every fixture.
//!
//! Fans, Align and phaser spreads count along X (MA3: Align works on X).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Off,
    /// `/` (MA3 fan): the first fixture moves the other way, the middle
    /// stays, the last moves most (fanning Pan out and in).
    Fan,
    /// `<`: first fixture moves least, last fixture most.
    Rise,
    /// `>`: first fixture moves most, last fixture least.
    Fall,
    /// `><`: the edges move most, the centre not at all.
    Edges,
    /// `<>`: the centre moves most, the edges not at all.
    Centre,
}

impl Align {
    /// Share of an encoder turn a fixture at position `t` (0..1) gets, with
    /// the values spaced by `curve`. The range runs from the first fixture to
    /// the last, for `><` and `<>` from each end to the centre (both halves alike).
    pub fn weight(self, curve: AlignTransition, t: f32) -> f32 {
        let half = 1.0 - (2.0 * t - 1.0).abs();
        match self {
            Align::Off => 1.0,
            Align::Fan => 2.0 * curve.at(t) - 1.0,
            Align::Rise => curve.at(t),
            Align::Fall => 1.0 - curve.at(t),
            Align::Edges => 1.0 - curve.at(half),
            Align::Centre => curve.at(half),
        }
    }
}

/// MA3 AlignTransition: how Align spaces the values along its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlignTransition {
    /// Equal gaps.
    #[default]
    Linear,
    /// Along a sine curve: small gaps at both ends, big ones between.
    Sinus,
    /// Small gaps at the beginning, growing towards the end.
    Slow,
    /// Big gaps at the beginning, shrinking towards the end.
    Fast,
}

impl AlignTransition {
    /// 0..1 along the range to 0..1 of the value.
    fn at(self, t: f32) -> f32 {
        match self {
            AlignTransition::Linear => t,
            AlignTransition::Sinus => (1.0 - (std::f32::consts::PI * t).cos()) / 2.0,
            AlignTransition::Slow => t * t,
            AlignTransition::Fast => t * (2.0 - t),
        }
    }
}

/// MA3 ShuffleMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShuffleMode {
    /// Linked for one shuffled axis, Unlinked for more.
    #[default]
    Auto,
    /// Fixtures on one grid line stay together.
    Linked,
    /// Every fixture shuffles on its own.
    Unlinked,
}

/// MA3 InvertStyle: which attributes an axis Invert flips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InvertStyle {
    #[default]
    Pan,
    Tilt,
    PanTilt,
    All,
}

/// MA3 Transform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transform {
    #[default]
    None,
    /// Inverted fixtures mirror their values (symmetrical looks over wings).
    Mirror,
}

/// One axis of the MAtricks (MA3 XBlock, XGroup, … and the X layers).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AxisMatricks {
    /// 0 or 1 = off.
    pub block: u32,
    pub group: u32,
    pub wings: u32,
    /// Fold the axis into lines of this many (into the next axis).
    pub width: u32,
    /// Seed; 0 = off. Same seed, same order.
    pub shuffle: u64,
    /// Moves the fixtures along the axis (wraps round).
    pub shift: i32,
    /// MA3 InvertX: inverted fixtures flip the InvertStyle attributes.
    pub invert: bool,
    /// Y and Z: the Next / Prev step on this axis (X steps live in the
    /// programmer). None = all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<usize>,
    /// Layers: [from, to] spread along the axis.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fade: Option<[f32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delay: Option<[f32; 2]>,
    /// Phaser speed in BPM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<[f32; 2]>,
    /// Phaser phase in degrees.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<[f32; 2]>,
}

impl AxisMatricks {
    fn grid_off(&self) -> bool {
        self.block <= 1
            && self.group <= 1
            && self.wings <= 1
            && self.width <= 1
            && self.shuffle == 0
            && self.shift == 0
            && self.step.is_none()
    }
    fn has_layers(&self) -> bool {
        self.fade.is_some() || self.delay.is_some() || self.speed.is_some() || self.phase.is_some()
    }
    fn block_n(&self) -> usize {
        self.block.max(1) as usize
    }
}

/// The layers MAtricks spread over the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Fade,
    Delay,
    Speed,
    Phase,
}

/// A fixture's MAtricks layer values (None = no axis sets that layer).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct LayerValues {
    pub fade: Option<f32>,
    pub delay: Option<f32>,
    /// BPM.
    pub speed: Option<f32>,
    /// Degrees.
    pub phase: Option<f32>,
}

/// Where MAtricks put a fixture on one axis.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Place {
    /// Next / Prev step (unit) on this axis.
    pub unit: usize,
    /// Units on this axis.
    pub units: usize,
    /// Fan slot and slot count after Groups and Wings.
    pub slot: (usize, usize),
    /// Fan position 0..1.
    pub t: f32,
    /// Group and wing number (0 = first).
    pub group: usize,
    pub wing: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "MatricksIn")]
pub struct Matricks {
    /// MA3 Active: off keeps every setting but the selection acts plain.
    pub active: bool,
    pub x: AxisMatricks,
    pub y: AxisMatricks,
    pub z: AxisMatricks,
    #[serde(default)]
    pub shuffle_mode: ShuffleMode,
    #[serde(default)]
    pub invert_style: InvertStyle,
    #[serde(default)]
    pub transform: Transform,
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub align_transition: AlignTransition,
}

impl Default for Matricks {
    fn default() -> Self {
        Matricks {
            active: true,
            x: AxisMatricks::default(),
            y: AxisMatricks::default(),
            z: AxisMatricks::default(),
            shuffle_mode: ShuffleMode::default(),
            invert_style: InvertStyle::default(),
            transform: Transform::default(),
            align: Align::default(),
            align_transition: AlignTransition::default(),
        }
    }
}

/// What a show file may hold: today's MAtricks, or the one-axis MAtricks
/// of shows saved before X / Y / Z (blocks, groups, wings, interleave,
/// shuffle, axis). Interleave n becomes XWidth n (the same Next / Prev).
#[derive(Deserialize)]
struct MatricksIn {
    #[serde(default = "yes")]
    active: bool,
    #[serde(default)]
    x: AxisMatricks,
    #[serde(default)]
    y: AxisMatricks,
    #[serde(default)]
    z: AxisMatricks,
    #[serde(default)]
    shuffle_mode: ShuffleMode,
    #[serde(default)]
    invert_style: InvertStyle,
    #[serde(default)]
    transform: Transform,
    #[serde(default)]
    align: Align,
    #[serde(default)]
    align_transition: AlignTransition,
    #[serde(default)]
    blocks: u32,
    #[serde(default)]
    groups: u32,
    #[serde(default)]
    wings: u32,
    #[serde(default)]
    interleave: u32,
    #[serde(default)]
    shuffle: u64,
    #[serde(default)]
    axis: Option<String>,
}

fn yes() -> bool {
    true
}

impl From<MatricksIn> for Matricks {
    fn from(m: MatricksIn) -> Self {
        let mut out = Matricks {
            active: m.active,
            x: m.x,
            y: m.y,
            z: m.z,
            shuffle_mode: m.shuffle_mode,
            invert_style: m.invert_style,
            transform: m.transform,
            align: m.align,
            align_transition: m.align_transition,
        };
        if m.blocks > 1 || m.groups > 1 || m.wings > 1 || m.shuffle != 0 || m.interleave > 1 {
            let a = if m.axis.as_deref() == Some("y") {
                &mut out.y
            } else {
                &mut out.x
            };
            a.block = m.blocks;
            a.group = m.groups;
            a.wings = m.wings;
            a.shuffle = m.shuffle;
            if m.interleave > 1 {
                out.x.width = m.interleave;
            }
        }
        out
    }
}

/// Fisher-Yates with a small xorshift: the same seed always gives the same
/// order, on every client (ui/src/lib/mx.ts has the same).
pub fn shuffled(seed: u64, n: usize) -> Vec<usize> {
    let mut out: Vec<usize> = (0..n).collect();
    if seed != 0 {
        let mut s = seed;
        for i in (1..n).rev() {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let j = (s % (i as u64 + 1)) as usize;
            out.swap(i, j);
        }
    }
    out
}

/// Fan slot (i, n) of unit `u` among `units`, after Groups and Wings.
fn slot(a: &AxisMatricks, u: usize, units: usize) -> (usize, usize, usize, usize) {
    let (mut i, mut cnt, mut group, mut wing) = (u, units, 0, 0);
    if a.group > 1 {
        let g = a.group as usize;
        group = i / g;
        i %= g;
        cnt = cnt.min(g);
    }
    if a.wings > 1 && cnt > 0 {
        let part = cnt.div_ceil(a.wings as usize);
        wing = i / part;
        let start = wing * part;
        let end = (start + part).min(cnt) - 1;
        // Odd wings run back to where the fan started, also when the last
        // wing is short.
        i = if wing % 2 == 1 { end - i } else { i - start };
        cnt = part;
    }
    (i, cnt, group, wing)
}

/// Fan position of a fixture for a layer. A Phase range that is a whole
/// circle (0 > 360, 360 > 0, 0 > 720) wraps: the last fixture would land
/// on the first one's phase, so the fixtures share the circle out evenly
/// instead (3 fixtures 0 > 360: 0, 120, 240), as MA3 does with Phase
/// 0 Thru 360.
fn layer_t(l: Layer, from: f32, to: f32, pl: &Place) -> f32 {
    let (i, cnt) = pl.slot;
    let span = (to - from).abs();
    if l == Layer::Phase && cnt > 1 && span >= 360.0 && (span % 360.0).abs() < 1e-3 {
        i as f32 / cnt as f32
    } else {
        pl.t
    }
}

impl Matricks {
    /// Share of an encoder turn the Align mode and transition give position `t`.
    pub fn align_weight(&self, t: f32) -> f32 {
        self.align.weight(self.align_transition, t)
    }

    /// Plain: nothing splits or spreads the selection (Active off counts).
    pub fn is_off(&self) -> bool {
        !self.active || self.axes().iter().all(|a| a.grid_off() && !a.has_layers())
    }

    /// Any of Fade / Delay / Speed / Phase set (and Active).
    pub fn has_layers(&self) -> bool {
        self.active && self.axes().iter().any(|a| a.has_layers())
    }

    pub fn axes(&self) -> [&AxisMatricks; 3] {
        [&self.x, &self.y, &self.z]
    }

    /// MAtricks with only these X settings.
    pub fn with_x(x: AxisMatricks) -> Matricks {
        Matricks {
            x,
            ..Default::default()
        }
    }

    /// Cells after Width (MA3: the axis folds into the next one).
    pub fn fold(&self, cells: &[(i32, i32, i32)]) -> Vec<(i32, i32, i32)> {
        let mut out = cells.to_vec();
        if !self.active {
            return out;
        }
        let span = |v: &[(i32, i32, i32)], k: usize| {
            let it = v.iter().map(|c| [c.0, c.1, c.2][k]);
            match (it.clone().min(), it.max()) {
                (Some(a), Some(b)) => b - a + 1,
                _ => 1,
            }
        };
        if self.x.width > 1 {
            let w = self.x.width as i32;
            let next = span(&out, 1);
            out = out
                .iter()
                .map(|&(x, y, z)| (x.rem_euclid(w), y + x.div_euclid(w) * next, z))
                .collect();
        }
        if self.y.width > 1 {
            let w = self.y.width as i32;
            let next = span(&out, 2);
            out = out
                .iter()
                .map(|&(x, y, z)| (x, y.rem_euclid(w), z + y.div_euclid(w) * next))
                .collect();
        }
        out
    }

    /// Where MAtricks put every fixture, per axis [X, Y, Z].
    pub fn places(&self, cells: &[(i32, i32, i32)]) -> Vec<[Place; 3]> {
        let f = self.fold(cells);
        let plain = AxisMatricks::default();
        let per: Vec<Vec<Place>> = (0..3)
            .map(|k| {
                let a = if self.active { self.axes()[k] } else { &plain };
                let coord = |c: &(i32, i32, i32)| [c.0, c.1, c.2][k];
                let mut lines: Vec<i32> = f.iter().map(coord).collect();
                lines.sort_unstable();
                lines.dedup();
                let n = lines.len();
                // pos_of[rank] = position after Shuffle and Shift.
                let mut pos_of = vec![0; n];
                for (pos, r) in shuffled(a.shuffle, n).into_iter().enumerate() {
                    pos_of[r] = pos;
                }
                let b = a.block_n();
                let units = n.div_ceil(b);
                f.iter()
                    .map(|c| {
                        let mut pos = pos_of[lines.binary_search(&coord(c)).unwrap()];
                        if a.shift != 0 && n > 0 {
                            pos = (pos as i64 + a.shift as i64).rem_euclid(n as i64) as usize;
                        }
                        let unit = pos / b;
                        let (i, cnt, group, wing) = slot(a, unit, units);
                        Place {
                            unit,
                            units,
                            slot: (i, cnt),
                            t: if cnt <= 1 {
                                0.0
                            } else {
                                i as f32 / (cnt - 1) as f32
                            },
                            group,
                            wing,
                        }
                    })
                    .collect()
            })
            .collect();
        (0..f.len())
            .map(|i| [per[0][i], per[1][i], per[2][i]])
            .collect()
    }

    /// Is this fixture in the Y and Z steps (X: the programmer's step)?
    pub fn in_yz_step(&self, p: &[Place; 3]) -> bool {
        !self.active
            || [(&self.y, &p[1]), (&self.z, &p[2])]
                .iter()
                .all(|(a, pl)| a.step.is_none_or(|s| pl.unit == s))
    }

    /// A layer's value for a fixture: each axis that sets it adds From +
    /// (To - From) * position. None when no axis sets it.
    pub fn layer(&self, p: &[Place; 3], l: Layer) -> Option<f32> {
        if !self.active {
            return None;
        }
        let mut v = None;
        for (a, pl) in self.axes().iter().zip(p) {
            let r = match l {
                Layer::Fade => a.fade,
                Layer::Delay => a.delay,
                Layer::Speed => a.speed,
                Layer::Phase => a.phase,
            };
            if let Some([from, to]) = r {
                *v.get_or_insert(0.0) += from + (to - from) * layer_t(l, from, to, pl);
            }
        }
        v
    }

    // ---- the one-dimensional view (along X) the rest of Pult uses ----

    /// X unit (Next / Prev step) of each fixture.
    pub fn units(&self, cells: &[(i32, i32, i32)]) -> Vec<usize> {
        self.places(cells).into_iter().map(|p| p[0].unit).collect()
    }

    /// Number of X Next/Prev steps.
    pub fn steps_of(&self, units: &[usize]) -> usize {
        units.iter().max().map_or(0, |m| m + 1)
    }

    /// Fixtures in the X `step` (all for None) that are also in the Y and
    /// Z steps, sorted by X unit (stable, so selection order within one).
    pub fn active_of(&self, places: &[[Place; 3]], step: Option<usize>) -> Vec<usize> {
        let mut out: Vec<usize> = (0..places.len())
            .filter(|&i| step.is_none_or(|s| places[i][0].unit == s) && self.in_yz_step(&places[i]))
            .collect();
        out.sort_by_key(|&i| places[i][0].unit);
        out
    }

    /// Fan slot of each of these X units (of the active fixtures) as (slot,
    /// slots): units are counted among themselves, then X Groups and Wings.
    pub fn slots_of(&self, units: &[usize]) -> Vec<(usize, usize)> {
        let mut distinct = units.to_vec();
        distinct.sort_unstable();
        distinct.dedup();
        let total = distinct.len();
        let plain = AxisMatricks::default();
        let a = if self.active { &self.x } else { &plain };
        units
            .iter()
            .map(|u| {
                let (i, n, _, _) = slot(a, distinct.binary_search(u).unwrap(), total);
                (i, n)
            })
            .collect()
    }

    /// Fan position 0..1 for each of these X units (see [`Self::slots_of`]).
    pub fn positions_of(&self, units: &[usize]) -> Vec<f32> {
        self.slots_of(units)
            .into_iter()
            .map(|(i, cnt)| {
                if cnt <= 1 {
                    0.0
                } else {
                    i as f32 / (cnt - 1) as f32
                }
            })
            .collect()
    }

    /// Default grid: n fixtures in one row.
    pub fn row(n: usize) -> Vec<(i32, i32, i32)> {
        (0..n).map(|k| (k as i32, 0, 0)).collect()
    }

    /// Next/Prev steps for n fixtures in one row.
    pub fn step_count(&self, n: usize) -> usize {
        self.steps_of(&self.units(&Self::row(n)))
    }

    /// Active indexes for n fixtures in one row.
    pub fn active(&self, n: usize, step: Option<usize>) -> Vec<usize> {
        self.active_of(&self.places(&Self::row(n)), step)
    }

    /// Fan positions of n fixtures in a row, in that order (no Shuffle).
    pub fn positions(&self, n: usize) -> Vec<f32> {
        let b = if self.active { self.x.block_n() } else { 1 };
        self.positions_of(&(0..n).map(|k| k / b).collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn x(a: AxisMatricks) -> Matricks {
        Matricks::with_x(a)
    }

    #[test]
    fn off_is_a_plain_ramp() {
        let m = Matricks::default();
        assert_eq!(m.positions(5), vec![0.0, 0.25, 0.5, 0.75, 1.0]);
        assert_eq!(m.step_count(5), 5);
        assert_eq!(m.active(5, Some(2)), vec![2]);
        assert_eq!(m.positions(1), vec![0.0]);
        assert!(m.is_off());
    }

    #[test]
    fn blocks_and_wings() {
        let m = x(AxisMatricks {
            block: 2,
            wings: 2,
            ..Default::default()
        });
        // 10 fixtures, 5 units, wings of 3: 0 1 2 | 1 0 (second wing mirrored)
        let p = m.positions(10);
        assert_eq!(p, vec![0.0, 0.0, 0.5, 0.5, 1.0, 1.0, 0.5, 0.5, 0.0, 0.0]);
        assert_eq!(m.step_count(10), 5);
        assert_eq!(m.active(10, Some(1)), vec![2, 3]);
    }

    #[test]
    fn width_steps_columns_like_interleave() {
        let m = x(AxisMatricks {
            width: 2,
            ..Default::default()
        });
        assert_eq!(m.step_count(10), 2);
        assert_eq!(m.active(10, Some(0)), vec![0, 2, 4, 6, 8]);
        assert_eq!(m.active(10, Some(1)), vec![1, 3, 5, 7, 9]);
    }

    #[test]
    fn old_interleave_reads_as_x_width() {
        let m: Matricks = serde_json::from_str(r#"{"blocks":0,"groups":3,"wings":0,"interleave":2,"shuffle":0,"align":"rise","axis":"x"}"#).unwrap();
        assert_eq!(m.x.width, 2);
        assert_eq!(m.x.group, 3);
        assert_eq!(m.align, Align::Rise);
        assert!(m.active);
        let y: Matricks = serde_json::from_str(r#"{"wings":2,"axis":"y"}"#).unwrap();
        assert_eq!(y.y.wings, 2);
        let back: Matricks = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        assert_eq!(back, m);
    }

    #[test]
    fn groups_restart_the_fan() {
        let m = x(AxisMatricks {
            group: 3,
            ..Default::default()
        });
        assert_eq!(m.positions(6), vec![0.0, 0.5, 1.0, 0.0, 0.5, 1.0]);
    }

    #[test]
    fn shuffle_is_a_stable_permutation() {
        let a = shuffled(42, 12);
        assert_eq!(a, shuffled(42, 12));
        let mut s = a.clone();
        s.sort();
        assert_eq!(s, (0..12).collect::<Vec<_>>());
        // The UI's TS port (ui/src/lib/mx.ts) gives the same order.
        assert_eq!(a, vec![3, 6, 5, 0, 8, 1, 7, 2, 9, 11, 4, 10]);
    }

    #[test]
    fn grid_columns_act_as_one_and_y_steps() {
        // Two rows of three: X counts columns, Y counts rows.
        let cells = [
            (0, 0, 0),
            (1, 0, 0),
            (2, 0, 0),
            (0, 1, 0),
            (1, 1, 0),
            (2, 1, 0),
        ];
        let mut m = Matricks::default();
        let u = m.units(&cells);
        assert_eq!(u, vec![0, 1, 2, 0, 1, 2]);
        assert_eq!(m.positions_of(&u), vec![0.0, 0.5, 1.0, 0.0, 0.5, 1.0]);
        let p = m.places(&cells);
        assert_eq!(m.active_of(&p, Some(1)), vec![1, 4]);
        m.y.step = Some(1);
        assert_eq!(m.active_of(&p, None), vec![3, 4, 5]);
        assert_eq!(m.active_of(&p, Some(2)), vec![5]);
    }

    #[test]
    fn layers_add_up_over_axes() {
        // 5 x 2 from XWidth 5, XWings 2, Phase X 0..360, Delay Y 0..0.5.
        let mut m = x(AxisMatricks {
            width: 5,
            wings: 2,
            phase: Some([0.0, 360.0]),
            ..Default::default()
        });
        m.y.delay = Some([0.0, 0.5]);
        let p = m.places(&Matricks::row(10));
        let ph: Vec<f32> = p
            .iter()
            .map(|p| m.layer(p, Layer::Phase).unwrap())
            .collect();
        assert_eq!(
            ph,
            vec![0.0, 120.0, 240.0, 120.0, 0.0, 0.0, 120.0, 240.0, 120.0, 0.0]
        );
        let d: Vec<f32> = p
            .iter()
            .map(|p| m.layer(p, Layer::Delay).unwrap())
            .collect();
        assert_eq!(d[0], 0.0);
        assert_eq!(d[9], 0.5);
        assert_eq!(m.layer(&p[0], Layer::Fade), None);
        m.active = false;
        assert_eq!(m.layer(&p[0], Layer::Phase), None);
        assert!(m.is_off());
    }

    #[test]
    fn full_circle_phase_does_not_double_up() {
        // MA3 Phase 0 Thru 360 over 3 fixtures: 0, 120, 240 (not 0, 180, 0).
        for r in [[0.0, 360.0], [360.0, 0.0], [0.0, 720.0]] {
            let m = x(AxisMatricks {
                phase: Some(r),
                ..Default::default()
            });
            let ph: Vec<f32> = m
                .places(&Matricks::row(3))
                .iter()
                .map(|p| m.layer(p, Layer::Phase).unwrap().rem_euclid(360.0))
                .collect();
            let mut s = ph.clone();
            s.sort_by(f32::total_cmp);
            s.dedup();
            assert_eq!(s.len(), 3, "{r:?} gave {ph:?}");
        }
        // A half range still runs first to last.
        let m = x(AxisMatricks {
            phase: Some([0.0, 180.0]),
            ..Default::default()
        });
        let ph: Vec<f32> = m
            .places(&Matricks::row(3))
            .iter()
            .map(|p| m.layer(p, Layer::Phase).unwrap())
            .collect();
        assert_eq!(ph, vec![0.0, 90.0, 180.0]);
    }

    #[test]
    fn shift_rotates() {
        let m = x(AxisMatricks {
            shift: 1,
            ..Default::default()
        });
        assert_eq!(m.units(&Matricks::row(4)), vec![1, 2, 3, 0]);
    }

    /// MA3: Slow = small gaps first, Fast = big gaps first, Sinus = small
    /// at both ends; every transition keeps the first and last value.
    #[test]
    fn align_transitions_space_the_values() {
        use AlignTransition::*;
        let gaps = |a: Align, c| -> Vec<f32> {
            let w: Vec<f32> = (0..5).map(|i| a.weight(c, i as f32 / 4.0)).collect();
            w.windows(2).map(|p| (p[1] - p[0]).abs()).collect()
        };
        for a in [Align::Fan, Align::Rise, Align::Fall] {
            for c in [Linear, Sinus, Slow, Fast] {
                for t in [0.0, 1.0] {
                    assert!(
                        (a.weight(c, t) - a.weight(Linear, t)).abs() < 1e-6,
                        "{a:?} {c:?}"
                    );
                }
            }
            assert!(gaps(a, Slow).windows(2).all(|g| g[0] < g[1]), "{a:?}");
            assert!(gaps(a, Fast).windows(2).all(|g| g[0] > g[1]), "{a:?}");
            let s = gaps(a, Sinus);
            assert!(s[0] < s[1] && s[3] < s[2], "{a:?}");
        }
        // Both halves of >< and <> are spaced alike.
        for a in [Align::Edges, Align::Centre] {
            for c in [Linear, Sinus, Slow, Fast] {
                assert!((a.weight(c, 0.25) - a.weight(c, 0.75)).abs() < 1e-6);
                assert!((a.weight(c, 0.5) - a.weight(Linear, 0.5)).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn align_weights() {
        assert_eq!(Align::Rise.weight(AlignTransition::Linear, 0.0), 0.0);
        assert_eq!(Align::Fall.weight(AlignTransition::Linear, 0.0), 1.0);
        assert_eq!(Align::Edges.weight(AlignTransition::Linear, 0.5), 0.0);
        assert_eq!(Align::Centre.weight(AlignTransition::Linear, 0.5), 1.0);
        assert_eq!(Align::Fan.weight(AlignTransition::Linear, 0.0), -1.0);
        assert_eq!(Align::Fan.weight(AlignTransition::Linear, 0.5), 0.0);
        assert_eq!(Align::Fan.weight(AlignTransition::Linear, 1.0), 1.0);
    }
}
