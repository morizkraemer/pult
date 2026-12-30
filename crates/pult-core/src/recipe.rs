//! MA3 recipes on cue lines.
//!
//! In MA3 a recipe line says "this selection gets these values, with these
//! MAtricks" and is *cooked* into fixed values. Pult's cue lines are
//! recipes already (target + content, resolved every frame), so nothing
//! needs cooking for a group or preset change to show. What this module
//! adds:
//! - [`LineMatricks`]: MAtricks kept on the line and applied live over the
//!   target's current fixtures: the phaser spread (Blocks, Groups, Wings,
//!   Shuffle) and fade / delay fanned From → To (MA3's Fade From X / To X,
//!   Delay From X / To X). Add a fixture to the group and it gets its place
//!   in the fan.
//! - [`cook_line`]: MA3 Cook, Pult style: turns a recipe line into fixed
//!   lines (fixtures instead of the group, values instead of the preset,
//!   spread and timing per fixture), so later edits to the group, preset
//!   or MAtricks no longer reach it.

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::matricks::{Layer, Matricks};
use crate::model::{AttributeValues, CueLine, LineContent, Show, Target};
use crate::FixtureId;

/// A cue line's own MAtricks (MA3 recipe MAtricks).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct LineMatricks {
    /// Blocks, Groups, Wings, Shuffle along the selection grid the group
    /// was stored with, else over the target in its order. Interleave and
    /// Align have no meaning on a line and are ignored.
    #[serde(flatten)]
    pub matricks: Matricks,
    /// Fade fanned [from, to] seconds across the target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade: Option<[f32; 2]>,
    /// Delay fanned [from, to] seconds across the target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay: Option<[f32; 2]>,
}

impl LineMatricks {
    /// (slot, slots) and fan position 0..1 of each fixture, in order, by
    /// its selection grid cell.
    pub fn slots(
        &self,
        ids: &[FixtureId],
        cells: &[(i32, i32, i32)],
    ) -> Vec<(FixtureId, (u32, u32), f32)> {
        let units = self.matricks.units(cells);
        let slots = self.matricks.slots_of(&units);
        ids.iter()
            .zip(slots)
            .map(|(f, (i, n))| {
                let t = if n <= 1 {
                    0.0
                } else {
                    i as f32 / (n - 1) as f32
                };
                (*f, (i as u32, n as u32), t)
            })
            .collect()
    }

    /// Does this change anything on a line?
    pub fn is_off(&self) -> bool {
        self.matricks.is_off() && self.fade.is_none() && self.delay.is_none()
    }
}

fn round(v: f32) -> f32 {
    (v.clamp(0.0, 600.0) * 1000.0).round() / 1000.0
}

impl CueLine {
    /// The MAtricks the line plays with: its pool object's, else its own;
    /// None when they change nothing.
    pub fn line_matricks(&self, show: &Show) -> Option<LineMatricks> {
        let pooled = self.matricks_pool.and_then(|n| pool_matricks(show, n));
        pooled.or(self.matricks).filter(|m| !m.is_off())
    }

    /// The MAtricks its preset plays with, where the line has none itself.
    pub fn preset_matricks(&self, show: &Show) -> Option<Matricks> {
        let LineContent::Preset(p) = self.content else {
            return None;
        };
        let m = show.preset(p)?.matricks.filter(|m| !m.is_off())?;
        self.line_matricks(show).is_none().then_some(m)
    }

    /// The line with its preset's MAtricks worked out: fade and delay per
    /// fixture, and a phaser's or range's spread unless the line brings one.
    fn with_preset_matricks(&self, show: &Show, m: &Matricks) -> CueLine {
        let mut l = self.clone();
        let ids = show.line_targets(self);
        let cells = show.line_cells(self);
        for (f, p) in ids.iter().zip(&m.places(&cells)) {
            let (fade, delay) = (m.layer(p, Layer::Fade), m.layer(p, Layer::Delay));
            if fade.is_none() && delay.is_none() {
                break;
            }
            let e = l.timing.entry(*f).or_default();
            e.fade = e.fade.or(fade.map(round));
            e.delay = e.delay.or(delay.map(round));
        }
        let own_places = !(l.spread.is_empty() && l.phase.is_empty() && l.speed.is_empty());
        if let (false, LineContent::Preset(id)) = (own_places, &self.content) {
            if let Some(p) = show
                .preset(*id)
                .filter(|p| p.phaser().is_some() || p.is_range())
            {
                let at = p.place(&ids, &cells);
                (l.spread, l.phase, l.speed) = (at.spread, at.phase, at.speed);
            }
        }
        l
    }

    /// The line as it plays now: with line MAtricks, the phaser spread and
    /// fanned fade / delay worked out over the target's current fixtures.
    /// A fixture's own timing (Fade / Delay layer at Store) still wins over
    /// the fan. Without line MAtricks its preset's count; without those too,
    /// it is the line itself.
    pub fn live(&self, show: &Show) -> Cow<'_, CueLine> {
        let Some(m) = self.line_matricks(show) else {
            return match self.preset_matricks(show) {
                Some(m) => Cow::Owned(self.with_preset_matricks(show, &m)),
                None => Cow::Borrowed(self),
            };
        };
        let ids = show.line_targets(self);
        let mut l = self.clone();
        let cells = show.line_cells(self);
        let slots = m.slots(&ids, &cells);
        if !m.matricks.is_off() {
            l.spread = slots.iter().map(|(f, s, _)| (*f, *s)).collect();
        }
        // Phase and Speed layers: each fixture's own phase / BPM on a
        // phaser line. Like the programmer's MAtricks, they win over the
        // phases the line or its phaser preset brings.
        if m.matricks.has_layers() && l.phaser(show).is_some() {
            let places = m.matricks.places(&cells);
            for (f, p) in ids.iter().zip(&places) {
                if let Some(ph) = m.matricks.layer(p, Layer::Phase) {
                    l.phase.insert(*f, ph.rem_euclid(360.0));
                }
                if let Some(sp) = m.matricks.layer(p, Layer::Speed) {
                    l.speed.insert(*f, sp.max(0.0));
                }
            }
        }
        for (f, _, t) in slots {
            let e = l.timing.entry(f).or_default();
            if let (None, Some([a, b])) = (e.fade, m.fade) {
                e.fade = Some(round(a + (b - a) * t));
            }
            if let (None, Some([a, b])) = (e.delay, m.delay) {
                e.delay = Some(round(a + (b - a) * t));
            }
        }
        l.timing
            .retain(|_, t| t.fade.is_some() || t.delay.is_some());
        Cow::Owned(l)
    }

    /// Is this a recipe line, one that follows something else (a group, a
    /// preset, or its own MAtricks)?
    pub fn is_recipe(&self) -> bool {
        matches!(self.target, Target::Group(_))
            || matches!(self.content, LineContent::Preset(_))
            || self.matricks.is_some()
            || self.matricks_pool.is_some()
    }
}

/// MAtricks pool object `n` as line MAtricks: its X Fade and Delay layers
/// become the line's fade and delay spread. The pool is kept by the UI in
/// `show.ui["matricks"]` ([{id, name, matricks}]); prototype shortcut until
/// the pool moves into the show model.
pub fn pool_matricks(show: &Show, n: u32) -> Option<LineMatricks> {
    let m = show.matricks_object(n)?.matricks;
    Some(LineMatricks {
        fade: m.x.fade,
        delay: m.x.delay,
        matricks: m,
    })
}

/// MA3 Cook for one line: fixed lines that show what the recipe line shows
/// now. Groups become fixture lists, static presets become values (one
/// line per set of identical values), line MAtricks become per-fixture
/// spread and timing. A line that is not a recipe comes back unchanged.
/// Presets that carry more than static values (a phaser preset) keep the
/// preset reference, only their target and MAtricks are fixed.
pub fn cook_line(show: &Show, line: &CueLine) -> Vec<CueLine> {
    if !line.is_recipe() {
        return vec![line.clone()];
    }
    let live = line.live(show).into_owned();
    let ids = show.line_targets(line);
    let base = CueLine {
        target: Target::Fixtures(ids.clone()),
        matricks: None,
        cooked: None,
        ..live.clone()
    };
    if !matches!(line.content, LineContent::Preset(_)) || line.phaser(show).is_some() {
        return vec![base];
    }
    // A static preset: its values, per fixture, grouped.
    let mut per: BTreeMap<FixtureId, AttributeValues> = BTreeMap::new();
    for (f, a, v) in crate::render::line_values(show, line) {
        per.entry(f).or_default().insert(a, v);
    }
    let mut groups: Vec<(AttributeValues, Vec<FixtureId>)> = Vec::new();
    for (f, v) in per {
        match groups.iter_mut().find(|(x, _)| *x == v) {
            Some((_, fs)) => fs.push(f),
            None => groups.push((v, vec![f])),
        }
    }
    groups
        .into_iter()
        .map(|(v, fs)| {
            let mains: Vec<FixtureId> = fs.iter().map(|f| f.main()).collect();
            CueLine {
                target: Target::Fixtures(fs.clone()),
                content: LineContent::Values(v),
                timing: base
                    .timing
                    .iter()
                    .filter(|(f, _)| fs.contains(f) || mains.contains(&f.main()))
                    .map(|(f, t)| (*f, *t))
                    .collect(),
                spread: BTreeMap::new(),
                ..base.clone()
            }
        })
        .collect()
}
