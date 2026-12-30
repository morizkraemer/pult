//! Range presets (MA3 calls it MAgic): a preset made of a few points. The
//! first fixture gets the first point, the last one the last point, and the
//! fixtures between get the values in between, however many there are.
//!
//! A point takes its values from another preset, per feature group, or
//! holds its own. [`RangePoint::step`] always holds the values: for a linked
//! group they are a copy, kept up to date by [`Show::sync_followers`], so a
//! deleted preset leaves them behind. A group a point does not hold runs
//! straight through from the point before to the point after.
//!
//! While the range is on, the preset's `content` is what its first point
//! holds, so whatever only asks which attributes a preset has keeps working.
//! Where a fixture sits comes from the line that uses the preset, like a
//! phaser's spread: line MAtricks, else the preset's, else the group's grid.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::attribute::PresetKind;
use crate::matricks::Matricks;
use crate::model::{CueLine, LineContent, PhaserStep, Preset, PresetId, Show};
use crate::{Attribute, FixtureId};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PresetRange {
    /// Off keeps the points, but the preset plays its own values.
    #[serde(default)]
    pub on: bool,
    #[serde(default)]
    pub points: Vec<RangePoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RangePoint {
    /// Feature groups that come from another preset.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub from: BTreeMap<PresetKind, PresetId>,
    /// The point's values, linked ones included.
    pub step: PhaserStep,
}

impl PresetRange {
    /// Every step, for changes that go through all stored values.
    pub fn steps_mut(&mut self) -> impl Iterator<Item = &mut PhaserStep> {
        self.points.iter_mut().map(|p| &mut p.step)
    }

    /// The points without their links (two shows number presets apart).
    pub fn unlinked(&self) -> PresetRange {
        let mut r = self.clone();
        r.points.iter_mut().for_each(|p| p.from.clear());
        r
    }
}

/// Attributes with nothing sensible between two values (a wheel slot, a
/// control macro): the fixture takes the nearest point's.
fn stepped(a: &Attribute) -> bool {
    match a {
        Attribute::ColorWheel | Attribute::Gobo | Attribute::Control => true,
        Attribute::Other(n) => {
            let wheel = n
                .strip_prefix("Gobo")
                .or_else(|| n.strip_prefix("Color"))
                .is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()));
            wheel || n.starts_with("ColorMacro")
        }
        _ => false,
    }
}

/// The value at `t` between the points that have one: `(place, value)`,
/// places rising from 0 to 1.
fn at(points: &[(f32, f32)], t: f32, stepped: bool) -> f32 {
    let hi = points.iter().position(|p| p.0 >= t);
    let (lo, hi) = match hi {
        None => return points[points.len() - 1].1,
        Some(0) => return points[0].1,
        Some(i) => (points[i - 1], points[i]),
    };
    let k = (t - lo.0) / (hi.0 - lo.0);
    match stepped {
        true if k <= 0.5 => lo.1,
        true => hi.1,
        false => lo.1 + (hi.1 - lo.1) * k,
    }
}

impl Preset {
    pub fn is_range(&self) -> bool {
        self.range.as_ref().is_some_and(|r| r.on)
    }

    /// Plays its own values from now on; the points stay for later.
    pub fn range_off(&mut self) {
        if let Some(r) = &mut self.range {
            r.on = false;
        }
    }

    /// What the range gives each target, `places` (0..1) in target order.
    /// A fixture's cells sit where the fixture sits.
    pub(crate) fn range_values(
        &self,
        show: &Show,
        targets: &[FixtureId],
        places: &[f32],
    ) -> Vec<(FixtureId, Attribute, f32)> {
        let Some(r) = &self.range else {
            return vec![];
        };
        let last = r.points.len().saturating_sub(1).max(1) as f32;
        let mut held: BTreeMap<(FixtureId, Attribute), Vec<(f32, f32)>> = BTreeMap::new();
        let mut point = Preset::new(self.id, "", self.kind);
        for (i, p) in r.points.iter().enumerate() {
            point.content.steps[0] = p.step.clone();
            for (f, a, v) in point.resolve(show, targets) {
                held.entry((f, a)).or_default().push((i as f32 / last, v));
            }
        }
        let t: BTreeMap<FixtureId, f32> = targets
            .iter()
            .copied()
            .zip(places.iter().copied())
            .collect();
        held.into_iter()
            .map(|((f, a), v)| {
                let t = t.get(&f).or_else(|| t.get(&f.main())).copied();
                let v = at(&v, t.unwrap_or(0.0), stepped(&a));
                (f, a, v)
            })
            .collect()
    }
}

impl CueLine {
    /// The range preset this line plays.
    pub fn range<'a>(&self, show: &'a Show) -> Option<&'a Preset> {
        match self.content {
            LineContent::Preset(id) => show.preset(id).filter(|p| p.is_range()),
            _ => None,
        }
    }

    /// Where each of the line's fixtures sits in its range, 0..1: by the
    /// line's spread (its own, from its MAtricks or the preset's), else
    /// along the selection grid: columns, or rows when there is one column.
    pub(crate) fn range_places(&self, show: &Show, ids: &[FixtureId]) -> Vec<f32> {
        let live = self.live(show);
        let slot = |f: &FixtureId| live.spread.get(f).or_else(|| live.spread.get(&f.main()));
        let placed: Option<Vec<(u32, u32)>> = ids.iter().map(|f| slot(f).copied()).collect();
        if let Some(s) = placed.filter(|s| s.iter().any(|(_, n)| *n > 1)) {
            return s
                .into_iter()
                .map(|(i, n)| i as f32 / n.saturating_sub(1).max(1) as f32)
                .collect();
        }
        let places = Matricks::default().places(&show.line_cells(self));
        let axis = (0..3).find(|k| places.first().is_some_and(|p| p[*k].units > 1));
        places.iter().map(|p| p[axis.unwrap_or(0)].t).collect()
    }
}

impl Show {
    /// Brings linked points up to date and gives every preset that plays a
    /// range its first point's values as content. A link goes (the values
    /// stay) when its preset is gone, in another pool, or not made of plain
    /// values itself.
    pub(crate) fn sync_ranges(&mut self) {
        for i in 0..self.presets.len() {
            let Some(mut r) = self.presets[i].range.take() else {
                continue;
            };
            let (id, kind) = (self.presets[i].id, self.presets[i].kind);
            for point in &mut r.points {
                point.step.relative.clear();
                let step = &mut point.step;
                point.from.retain(|k, src| {
                    let src = self.preset(*src).filter(|s| {
                        s.kind == *k
                            && s.id != id
                            && *k != PresetKind::All
                            && (kind == PresetKind::All || kind == *k)
                            && !s.is_range()
                            && s.phaser().is_none()
                    });
                    let Some(src) = src else {
                        return false;
                    };
                    for l in step.layers_mut() {
                        l.retain(|a, _| a.family() != *k);
                    }
                    for (level, a, v) in src.fixed_entries() {
                        step.layer_mut(&level).insert(a, v);
                    }
                    true
                });
                step.prune();
            }
            let p = &mut self.presets[i];
            if r.on {
                let mut c = Preset::empty_content();
                c.name = std::mem::take(&mut p.content.name);
                for point in &r.points {
                    let mut one = Preset::empty_content();
                    one.steps[0] = point.step.clone();
                    for (level, a, v) in crate::phaser::fixed_entries(&one) {
                        c.steps[0].layer_mut(&level).entry(a).or_insert(v);
                    }
                }
                p.content = c;
                p.spread = None;
            }
            p.range = Some(r);
        }
    }
}
