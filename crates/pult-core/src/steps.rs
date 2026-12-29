//! MA3 programmer steps. Every programmer value sits in a step; a normal
//! value is step 1. Going to step 2 (Next Step, the step bar's ›) and
//! giving a value there makes that attribute a phaser. Attributes with a
//! value in step 1 only stay static.
//!
//! Pult keeps step 1 of a static attribute in the programmer's values (as
//! before) and an attribute with steps as a programmer phaser line (one per
//! selection target, [`LineContent::Phaser`]). Step values are kept per
//! unit ([`PhaserStep::fixtures`]) when the fixtures differ, so a fan in
//! step 2 stays a fan. The encoder layers of a phaser (Speed, Phase,
//! Accel, Decel, Transition, Width, Relative) act on those lines.

use crate::attribute::Attribute;
use crate::model::{CueLine, FixtureId, LineContent, Phaser, PhaserStep, Show, Target};
use crate::state::{phaser_key, EngineState, PhaseOp, StateError};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Where the step bar goes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepMove {
    /// Next step; past the last one a new, empty step (MA3 "3 / 2").
    Next,
    Prev,
    /// Toggles All steps.
    All,
    First,
    /// Step n, counted from 1 (MA3 `Step 3`).
    Goto(usize),
}

/// What the step swipey does to the current step of the selection's
/// programmer phasers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepEdit {
    Delete,
    InsertBefore,
    InsertAfter,
    /// A copy of this step right after it.
    CopyNext,
    MoveLeft,
    MoveRight,
    /// Every step but step 1 goes: the phaser is static again.
    KeepFirst,
}

/// MA3 encoder layers that act on phasers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaserLayer {
    /// Offset on top of the absolute value, per step.
    Relative,
    /// Whole phaser, per attribute: BPM.
    Speed,
    /// Whole phaser, per fixture: degrees.
    Phase,
    /// Per step, per attribute.
    Accel,
    Decel,
    /// Per step.
    Transition,
    /// Per step, beats.
    Width,
    /// Whole phaser: beats in one cycle (MA3 Measure). Unset, the cycle is
    /// the steps' widths added; the first turn starts from there. Lands on
    /// quarter beats (a turn of a quarter or more) or eighths.
    Measure,
}

impl PhaserLayer {
    /// Layers set per step (the rest are for the whole phaser).
    pub fn per_step(self) -> bool {
        !matches!(
            self,
            PhaserLayer::Speed | PhaserLayer::Phase | PhaserLayer::Measure
        )
    }
}

/// A value for one unit attribute: absolute, or a move from what it has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StepWrite {
    Set(f32),
    Nudge(f32),
}

fn clamp01(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Units of a line's target that `unit` belongs to.
fn holds(show: &Show, line: &CueLine, unit: FixtureId) -> bool {
    show.line_targets(line)
        .iter()
        .any(|f| *f == unit || *f == unit.main())
}

/// One unit as the step layers see it.
fn key(show: &Show, unit: FixtureId) -> crate::phaser::UnitKey<'_> {
    crate::phaser::UnitKey {
        id: unit,
        ty: show
            .fixture(unit.main())
            .map(|f| f.fixture_type.as_str())
            .unwrap_or_default(),
    }
}

/// True if line `l`'s phaser `p` drives `attr`'s absolute value: an own
/// phaser holds the attribute in its steps; a called preset only when its
/// steps move it (a value in one step is the preset's fixed value).
fn drives(l: &CueLine, p: &Phaser, attr: &Attribute) -> bool {
    match &l.content {
        LineContent::Preset(_) => crate::phaser::moves_absolute(p, attr),
        _ => crate::phaser::has_absolute(p, attr),
    }
}

/// The value one unit has in each step, gaps filled from the step before
/// (MA3: a step without the attribute keeps the previous value).
fn filled(show: &Show, p: &Phaser, attr: &Attribute, unit: FixtureId) -> Vec<Option<f32>> {
    let k = Some(key(show, unit));
    let first = p
        .steps
        .iter()
        .find_map(|s| crate::phaser::step_value(p, s, attr, false, k));
    let mut last = first;
    p.steps
        .iter()
        .map(|s| {
            if let Some(v) = crate::phaser::step_value(p, s, attr, false, k) {
                last = Some(v);
            }
            last
        })
        .collect()
}

/// True if the phaser gives `unit` a value for `attr` in some step. A
/// line can hold a unit without giving it the attribute: the other
/// fixtures of its target took it into their steps while this one runs it
/// on another line.
fn gives(show: &Show, p: &Phaser, attr: &Attribute, unit: FixtureId) -> bool {
    let k = Some(key(show, unit));
    p.steps
        .iter()
        .any(|s| crate::phaser::step_value(p, s, attr, false, k).is_some())
}

/// A new step: MA3 linear (Accel and Decel 0 %), no values.
fn empty_step() -> PhaserStep {
    let mut s = PhaserStep::new(Default::default());
    s.accel = 0.0;
    s.decel = 0.0;
    s
}

/// Moves values that every unit of the line has alike into the step's
/// shared values, and drops per-unit values equal to them.
fn tidy(show: &Show, line: &mut CueLine, attrs: &BTreeSet<Attribute>) {
    let targets = show.line_targets(line);
    let LineContent::Phaser(p) = &mut line.content else {
        return;
    };
    for a in attrs {
        let units = show.expand(&targets, a);
        if units.is_empty() {
            continue;
        }
        for st in &mut p.steps {
            let own: Vec<Option<f32>> = units
                .iter()
                .map(|u| {
                    st.fixtures
                        .get(u)
                        .and_then(|v| v.get(a))
                        .or_else(|| st.fixtures.get(&u.main()).and_then(|v| v.get(a)))
                        .copied()
                })
                .collect();
            let all_same = own.iter().all(|v| v.is_some())
                && own
                    .windows(2)
                    .all(|w| (w[0].unwrap() - w[1].unwrap()).abs() < 1e-6);
            if all_same {
                st.values.insert(a.clone(), own[0].unwrap());
                for v in st.fixtures.values_mut() {
                    v.remove(a);
                }
            } else if let Some(shared) = st.values.get(a).copied() {
                for v in st.fixtures.values_mut() {
                    if v.get(a).is_some_and(|x| (x - shared).abs() < 1e-6) {
                        v.remove(a);
                    }
                }
            }
            st.fixtures.retain(|_, v| !v.is_empty());
        }
    }
}

impl EngineState {
    /// Units (fixtures and their cells) the step bar works on: the active
    /// selection (the Next/Prev fixture while stepping).
    fn step_units(&self, show: &Show) -> BTreeSet<FixtureId> {
        self.programmer
            .active_selection()
            .into_iter()
            .flat_map(|f| show.with_cells(f))
            .collect()
    }

    /// Indices of active programmer lines with a phaser on these units.
    fn phaser_lines(&self, show: &Show, units: &BTreeSet<FixtureId>) -> Vec<usize> {
        self.programmer
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.phaser(show).is_some())
            .filter(|(_, l)| units.iter().any(|u| holds(show, l, *u)))
            .map(|(i, _)| i)
            .collect()
    }

    /// How many steps the selection's programmer phasers have (1 when
    /// there are none): the "m" of the step bar's "n / m". With nothing
    /// selected: any programmer phaser's (the phaser editor still edits it).
    pub fn phaser_step_count(&self, show: &Show) -> usize {
        let units = self.step_units(show);
        let lines = if units.is_empty() {
            (0..self.programmer.lines.len()).collect()
        } else {
            self.phaser_lines(show, &units)
        };
        lines
            .into_iter()
            .filter_map(|i| self.programmer.lines[i].phaser(show))
            .map(|p| p.steps.len())
            .max()
            .unwrap_or(1)
            .max(1)
    }

    /// The step bar: Next / Prev step, All steps, Step n.
    pub fn move_step(&mut self, show: &Show, mv: StepMove) {
        let count = self.phaser_step_count(show);
        let p = &mut self.programmer;
        match mv {
            StepMove::Next => {
                p.phaser_step = (p.phaser_step + 1).min(count);
                p.all_steps = false;
            }
            StepMove::Prev => {
                p.phaser_step = p.phaser_step.min(count).saturating_sub(1);
                p.all_steps = false;
            }
            StepMove::All => p.all_steps = !p.all_steps,
            StepMove::First => {
                p.phaser_step = 0;
                p.all_steps = false;
            }
            StepMove::Goto(n) => {
                p.phaser_step = n.max(1).min(count + 1) - 1;
                p.all_steps = false;
            }
        }
    }

    /// Turns phaser presets on these units into the programmer's own
    /// phasers (MA3 edits the steps; the preset stays as stored). Their
    /// static values stay as programmer values; the cycle carries on.
    fn cook_preset_phasers(&mut self, show: &Show, units: &BTreeSet<FixtureId>) {
        self.cook_where(show, |l| units.iter().any(|u| holds(show, l, *u)));
    }

    /// MA3: the Phaser editor changes a called phaser preset. The first
    /// change cooks it into the programmer's own phaser (linked to the
    /// preset, see [`Phaser::from_preset`]); later ones edit that phaser.
    /// The preset itself stays as stored until Update / Store. Returns the
    /// programmer phaser's id, or None if the preset does not run in the
    /// programmer.
    pub fn edit_preset_phaser(
        &mut self,
        show: &Show,
        preset: crate::model::PresetId,
        phaser: Phaser,
    ) -> Option<crate::model::PhaserId> {
        let cooked = |s: &Self| {
            s.programmer
                .lines
                .iter()
                .chain(&s.programmer.inactive_lines)
                .filter_map(|l| match &l.content {
                    LineContent::Phaser(p) if p.from_preset == Some(preset) => Some(p.id),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let mut ids = cooked(self);
        if ids.is_empty() {
            self.cook_where(show, |l| l.content == LineContent::Preset(preset));
            ids = cooked(self);
        }
        let last = *ids.last()?;
        for id in ids {
            let mut p = phaser.clone();
            p.id = id;
            p.from_preset = Some(preset);
            // Fixed values (one step only) are programmer values once
            // cooked; the programmer's phaser holds what moves.
            let targets: Vec<FixtureId> = self
                .programmer
                .lines
                .iter()
                .chain(&self.programmer.inactive_lines)
                .find(|l| matches!(&l.content, LineContent::Phaser(q) if q.id == id))
                .map(|l| show.line_targets(l))
                .unwrap_or_default();
            // Only fixed values changed in this edit: the editor sends the
            // whole preset each time, and must not undo encoder changes.
            let stored: BTreeSet<_> = show
                .preset(preset)
                .map(|pr| crate::phaser::fixed_values(show, &pr.content, &targets))
                .unwrap_or_default()
                .into_iter()
                .map(|(u, a, v)| (u, a, v.to_bits()))
                .collect();
            for (u, a, v) in crate::phaser::fixed_values(show, &p, &targets) {
                if !stored.contains(&(u.clone(), a.clone(), v.to_bits())) {
                    self.programmer.values.entry(u).or_default().insert(a, v);
                }
            }
            crate::phaser::strip_fixed(&mut p);
            self.edit_programmer_phaser(p);
        }
        Some(last)
    }

    fn cook_where(&mut self, show: &Show, pick: impl Fn(&CueLine) -> bool) {
        let mut next = self.programmer.next_phaser_id();
        let mut moved = Vec::new();
        let mut statics = Vec::new();
        for l in &mut self.programmer.lines {
            let LineContent::Preset(id) = l.content else {
                continue;
            };
            let Some(ph) = show.preset(id).and_then(|p| p.phaser()) else {
                continue;
            };
            if !pick(l) {
                continue;
            }
            // The preset's fixed values become programmer values, its
            // moving ones the programmer's own phaser.
            statics.extend(crate::render::line_values(show, l));
            let old = phaser_key(l);
            let mut own = ph.clone();
            crate::phaser::strip_fixed(&mut own);
            own.id = next;
            own.from_preset = Some(id);
            next += 1;
            l.content = LineContent::Phaser(Box::new(own));
            if let (Some(o), Some(n)) = (old, phaser_key(l)) {
                moved.push((o, n));
            }
        }
        for (id, a, v) in statics {
            self.programmer
                .values
                .entry(id)
                .or_default()
                .entry(a)
                .or_insert(v);
        }
        for (old, new) in moved {
            self.rekey_phaser(&old, &new);
        }
    }

    /// A phaser line got a new key: its start time and clocks follow.
    fn rekey_phaser(&mut self, old: &str, new: &str) {
        if let Some(t) = self.programmer.phaser_started.get(old).copied() {
            self.programmer.phaser_started.insert(new.to_string(), t);
        }
        let clocks: Vec<(String, crate::state::ClockMark)> = self
            .phaser_clocks
            .iter()
            .filter_map(|(k, v)| {
                let rest = k.strip_prefix(old)?;
                (rest.is_empty() || rest.starts_with('/')).then(|| (format!("{new}{rest}"), *v))
            })
            .collect();
        self.phaser_clocks.extend(clocks);
    }

    /// True if a programmer phaser gives `attr` on `unit` absolute values
    /// (steps). A relative layer alone runs on top of a static value.
    fn phased(&self, show: &Show, unit: FixtureId, attr: &Attribute) -> bool {
        self.programmer.lines.iter().any(|l| {
            l.phaser(show).is_some_and(|p| {
                drives(l, p, attr) && holds(show, l, unit) && gives(show, p, attr, unit)
            })
        })
    }

    /// True if a programmer phaser moves `attr` on `unit` in any layer.
    fn moved(&self, show: &Show, unit: FixtureId, attr: &Attribute) -> bool {
        self.programmer.lines.iter().any(|l| {
            l.phaser(show)
                .is_some_and(|p| crate::phaser::attributes(p).contains(attr))
                && holds(show, l, unit)
        })
    }

    /// Splits units an `attr` value goes to into those whose value goes
    /// into programmer steps and those that take a plain static value.
    /// Step 2 and later (and All steps on a phaser) always write steps; at
    /// step 1 only units a programmer phaser already moves `attr` on do
    /// (MA3: the encoder then edits step 1 of that phaser).
    pub fn split_steps(
        &self,
        show: &Show,
        units: &[FixtureId],
        attr: &Attribute,
    ) -> (Vec<FixtureId>, Vec<FixtureId>) {
        let p = &self.programmer;
        if p.phaser_step > 0 && !p.all_steps {
            return (units.to_vec(), Vec::new());
        }
        units.iter().partition(|u| self.phased(show, **u, attr))
    }

    /// Writes values into the current step (or every step with All
    /// steps) of the programmer phasers, making them where needed (MA3:
    /// a value in step 2 makes a phaser). `now` starts a new phaser's
    /// cycle.
    pub fn write_steps(
        &mut self,
        show: &Show,
        writes: &[(FixtureId, Attribute, StepWrite)],
        now: f64,
    ) -> Result<(), StateError> {
        if writes.is_empty() {
            return Ok(());
        }
        let units: BTreeSet<FixtureId> = writes.iter().map(|w| w.0).collect();
        let attrs: BTreeSet<Attribute> = writes.iter().map(|w| w.1.clone()).collect();
        self.cook_preset_phasers(show, &units);
        self.flatten_static_presets(show, &units, &attrs);
        self.programmer.fresh = true;
        let under = crate::render::resolve_static(show, self, now);
        let targets = self.programmer.targets();
        let slots = self.programmer.phaser_slots();
        let all = self.programmer.all_steps;
        let step = self.programmer.phaser_step;
        let mut touched: BTreeMap<usize, BTreeSet<Attribute>> = BTreeMap::new();
        for (unit, attr, w) in writes {
            // 1. A programmer phaser already moving it on this unit.
            let absolute = |l: &CueLine| matches!(&l.content, LineContent::Phaser(p) if p.mode != crate::model::PhaserMode::Relative);
            let mut li = self.programmer.lines.iter().position(|l| {
                absolute(l)
                    && holds(show, l, *unit)
                    && l.phaser(show)
                        .is_some_and(|p| drives(l, p, attr) && gives(show, p, attr, *unit))
            });
            if li.is_none() {
                // 2. The programmer phaser of the selection target that
                // holds the unit takes the attribute, else 3. a new one.
                let Some(target) = targets
                    .iter()
                    .find(|t| {
                        show.resolve_target(t)
                            .iter()
                            .any(|f| *f == *unit || *f == unit.main())
                    })
                    .cloned()
                else {
                    continue;
                };
                // MA3 has one phaser in the programmer: a relative one
                // (a position Form) takes the attribute too, as its
                // relative layer (values move into `relative`).
                li = self
                    .programmer
                    .lines
                    .iter()
                    .position(|l| l.target == target && absolute(l))
                    .or_else(|| {
                        self.programmer.lines.iter().position(|l| {
                            l.target == target && matches!(&l.content, LineContent::Phaser(_))
                        })
                    });
                if let Some(LineContent::Phaser(p)) =
                    li.map(|i| &mut self.programmer.lines[i].content)
                {
                    crate::phaser::to_layered(p);
                }
                if li.is_none() {
                    li = Some(self.new_step_line(show, target, &slots, now));
                }
                // The attribute joins this phaser: step 1 takes the value
                // the unit has now (its programmer value moves in).
                let i = li.unwrap();
                let line_units: Vec<FixtureId> = {
                    let l = &self.programmer.lines[i];
                    show.expand(&show.line_targets(l), attr)
                };
                for u in line_units {
                    // A unit another line already runs this attribute on
                    // stays there (Next-stepped fixture first, whole
                    // selection after): two phasers on one value fight.
                    if u != *unit && self.phased(show, u, attr) {
                        continue;
                    }
                    let seed = self.take_static(u, attr).unwrap_or_else(|| {
                        under
                            .get(&u)
                            .and_then(|v| v.get(attr))
                            .copied()
                            .or_else(|| show.unit(u).map(|x| x.default(attr)))
                            .unwrap_or(0.0)
                    });
                    if let LineContent::Phaser(p) = &mut self.programmer.lines[i].content {
                        if p.steps.is_empty() {
                            p.steps.push(empty_step());
                        }
                        p.steps[0]
                            .fixtures
                            .entry(u)
                            .or_default()
                            .insert(attr.clone(), seed);
                    }
                }
            }
            let i = li.unwrap();
            // Static values under a phaser would be stored twice.
            self.take_static(*unit, attr);
            let LineContent::Phaser(p) = &mut self.programmer.lines[i].content else {
                continue;
            };
            p.shape = None;
            while p.steps.len() <= step && !all {
                p.steps.push(empty_step());
            }
            let have = filled(show, p, attr, *unit);
            let which: Vec<usize> = if all {
                (0..p.steps.len()).collect()
            } else {
                vec![step]
            };
            for k in which {
                let cur = have
                    .get(k)
                    .copied()
                    .flatten()
                    .or_else(|| have.iter().rev().flatten().next().copied());
                let v = match w {
                    StepWrite::Set(v) => clamp01(*v),
                    StepWrite::Nudge(d) => clamp01(cur.unwrap_or(0.0) + d),
                };
                p.steps[k]
                    .fixtures
                    .entry(*unit)
                    .or_default()
                    .insert(attr.clone(), v);
            }
            touched.entry(i).or_default().insert(attr.clone());
        }
        for (i, attrs) in touched {
            let mut line = std::mem::take(&mut self.programmer.lines[i]);
            tidy(show, &mut line, &attrs);
            self.programmer.lines[i] = line;
        }
        Ok(())
    }

    /// Static preset lines in the programmer that give one of `attrs` to
    /// one of `units` hand those keys over to plain programmer values, so
    /// step 1 of a phaser can take them over. Only those keys leave the
    /// line (MA3 per-attribute link); the rest keep the preset link.
    fn flatten_static_presets(
        &mut self,
        show: &Show,
        units: &BTreeSet<FixtureId>,
        attrs: &BTreeSet<Attribute>,
    ) {
        let mut vals = Vec::new();
        self.programmer.lines.retain_mut(|l| {
            if !matches!(l.content, LineContent::Preset(_)) || l.phaser(show).is_some() {
                return true;
            }
            let got = crate::render::line_values(show, l);
            let hit = |f: &FixtureId, a: &Attribute| {
                attrs.contains(a) && (units.contains(f) || units.contains(&f.main()))
            };
            let n = got.len();
            let taken: Vec<_> = got.into_iter().filter(|(f, a, _)| hit(f, a)).collect();
            if taken.is_empty() {
                return true;
            }
            let all = taken.len() == n;
            for (f, a, _) in &taken {
                let e = l.except.entry(*f).or_default();
                if !e.contains(a) {
                    e.push(a.clone());
                    e.sort();
                }
            }
            vals.extend(taken);
            !all
        });
        // Two presets on one key: the later call wins.
        for (id, a, v) in vals.into_iter().rev() {
            self.programmer
                .values
                .entry(id)
                .or_default()
                .entry(a)
                .or_insert(v);
        }
    }

    /// A static preset at step 2 or later (or on All steps of a phaser)
    /// goes into the steps as values. Returns false when the preset is to
    /// be applied as a normal static preset (step 1).
    pub(crate) fn preset_into_steps(
        &mut self,
        show: &Show,
        preset: crate::model::PresetId,
        now: f64,
    ) -> Result<bool, StateError> {
        let p = &self.programmer;
        if p.phaser_step == 0 && !p.all_steps {
            return Ok(false);
        }
        let vals = self.preset_values(show, preset);
        let mut writes = Vec::new();
        let mut statics = Vec::new();
        for (u, a, v) in vals {
            let step = self.programmer.phaser_step > 0 && !self.programmer.all_steps;
            if step || self.phased(show, u, &a) {
                writes.push((u, a, StepWrite::Set(v)));
            } else {
                statics.push((u, a, v));
            }
        }
        if writes.is_empty() {
            return Ok(false);
        }
        self.write_steps(show, &writes, now)?;
        for (u, a, v) in statics {
            self.put_value_only(u, &a, v);
        }
        Ok(true)
    }

    /// What a static preset gives the selection, unit by unit.
    fn preset_values(
        &self,
        show: &Show,
        preset: crate::model::PresetId,
    ) -> Vec<(FixtureId, Attribute, f32)> {
        let units = self.step_units(show);
        self.programmer
            .targets()
            .into_iter()
            .flat_map(|target| {
                crate::render::line_values(
                    show,
                    &CueLine {
                        target,
                        content: LineContent::Preset(preset),
                        ..Default::default()
                    },
                )
            })
            .filter(|(u, _, _)| units.contains(u) || units.contains(&u.main()))
            .collect()
    }

    /// MA3 hold Step + tap presets: each preset goes into its own step.
    /// The first goes where the step bar is; a later one moves on to the
    /// next step when the current one already holds its attributes.
    pub fn apply_preset_stepped(
        &mut self,
        show: &Show,
        preset: crate::model::PresetId,
        now: f64,
    ) -> Result<(), StateError> {
        let vals = self.preset_values(show, preset);
        let k = self.programmer.phaser_step;
        let taken = vals.iter().any(|(u, a, _)| {
            if k == 0 {
                let p = &self.programmer;
                p.values.get(u).is_some_and(|v| v.contains_key(a))
                    || p.lines.iter().any(|l| {
                        l.phaser(show).is_none()
                            && crate::render::line_values(show, l)
                                .iter()
                                .any(|(f, b, _)| f == u && b == a)
                    })
                    || self.phased(show, *u, a)
            } else {
                self.programmer.lines.iter().any(|l| {
                    l.phaser(show).is_some_and(|p| {
                        holds(show, l, *u)
                            && p.steps.get(k).is_some_and(|s| {
                                crate::phaser::step_value(p, s, a, false, Some(key(show, *u)))
                                    .is_some()
                            })
                    })
                })
            }
        });
        self.programmer.all_steps = false;
        if taken {
            self.programmer.phaser_step = k + 1;
        }
        self.apply_preset_at(show, preset, now)
    }

    /// Takes a unit's static programmer value (active, else inactive) out
    /// of the programmer and returns it.
    fn take_static(&mut self, unit: FixtureId, attr: &Attribute) -> Option<f32> {
        let p = &mut self.programmer;
        let mut got = None;
        for vals in [&mut p.inactive_values, &mut p.values] {
            if let Some(m) = vals.get_mut(&unit) {
                if let Some(v) = m.remove(attr) {
                    got = Some(v);
                }
                if m.is_empty() {
                    vals.remove(&unit);
                }
            }
        }
        got
    }

    /// A new programmer phaser line for steps on `target`: MA3 defaults
    /// (60 BPM, a beat per step, linear, all fixtures in phase).
    fn new_step_line(
        &mut self,
        show: &Show,
        target: Target,
        slots: &BTreeMap<FixtureId, (u32, u32)>,
        now: f64,
    ) -> usize {
        let phaser = Phaser {
            id: self.programmer.next_phaser_id(),
            phase_from: 0.0,
            phase_to: 0.0,
            sync: !self.programmer.sync_off,
            ..Default::default()
        };
        let fixtures: BTreeSet<FixtureId> = show.resolve_target(&target).into_iter().collect();
        let line = CueLine {
            target,
            content: LineContent::Phaser(Box::new(phaser)),
            spread: slots
                .iter()
                .filter(|(f, _)| fixtures.contains(f))
                .map(|(f, s)| (*f, *s))
                .collect(),
            ..Default::default()
        };
        if let Some(k) = phaser_key(&line) {
            self.programmer.phaser_started.insert(k, now);
        }
        self.programmer.lines.push(line);
        self.programmer.lines.len() - 1
    }

    /// The step swipey: delete, insert, copy or move the current step of
    /// the selection's programmer phasers. A phaser left with one step is
    /// static again (its values go back into the programmer).
    pub fn edit_steps(&mut self, show: &Show, op: StepEdit) -> Result<(), StateError> {
        let units = self.step_units(show);
        if units.is_empty() {
            return Err(StateError::NoSelection);
        }
        self.cook_preset_phasers(show, &units);
        let k = self.programmer.phaser_step;
        let lines = self.phaser_lines(show, &units);
        if lines.is_empty() {
            return Err(StateError::NoPhaser("anything".into()));
        }
        for &i in &lines {
            let LineContent::Phaser(p) = &mut self.programmer.lines[i].content else {
                continue;
            };
            let n = p.steps.len();
            p.shape = None;
            match op {
                StepEdit::Delete if k < n => {
                    // Step 1 going: its values move to the new first step
                    // where that step has none.
                    let gone = p.steps.remove(k);
                    if k == 0 {
                        if let Some(first) = p.steps.first_mut() {
                            for (a, v) in gone.values {
                                first.values.entry(a).or_insert(v);
                            }
                            for (u, vals) in gone.fixtures {
                                let m = first.fixtures.entry(u).or_default();
                                for (a, v) in vals {
                                    m.entry(a).or_insert(v);
                                }
                            }
                        }
                    }
                }
                StepEdit::KeepFirst => p.steps.truncate(1),
                StepEdit::InsertBefore if k <= n => p.steps.insert(k, empty_step()),
                StepEdit::InsertAfter if k < n => p.steps.insert(k + 1, empty_step()),
                StepEdit::CopyNext if k < n => {
                    let c = p.steps[k].clone();
                    p.steps.insert(k + 1, c);
                }
                StepEdit::MoveLeft if k > 0 && k < n => p.steps.swap(k, k - 1),
                StepEdit::MoveRight if k + 1 < n => p.steps.swap(k, k + 1),
                _ => {}
            }
        }
        // Phasers down to one step are static values again.
        let mut statics = Vec::new();
        let mut keep = Vec::new();
        for (i, l) in std::mem::take(&mut self.programmer.lines)
            .into_iter()
            .enumerate()
        {
            let flat = lines.contains(&i)
                && matches!(&l.content, LineContent::Phaser(p) if p.steps.len() <= 1
                    && p.steps.iter().all(|s| s.relative.is_empty()));
            if !flat {
                keep.push(l);
                continue;
            }
            let LineContent::Phaser(p) = &l.content else {
                unreachable!()
            };
            let targets = show.line_targets(&l);
            for a in crate::phaser::attributes(p) {
                for u in show.expand(&targets, &a) {
                    if let Some(v) = crate::phaser::unit_first_absolute(p, &a, key(show, u)) {
                        statics.push((u, a.clone(), v));
                    }
                }
            }
        }
        self.programmer.lines = keep;
        for (u, a, v) in statics {
            self.put_value_only(u, &a, v);
        }
        let count = self.phaser_step_count(show);
        let p = &mut self.programmer;
        p.phaser_step = match op {
            StepEdit::InsertAfter | StepEdit::CopyNext => k + 1,
            StepEdit::MoveLeft => k.saturating_sub(1),
            StepEdit::MoveRight => k + 1,
            StepEdit::KeepFirst => 0,
            StepEdit::Delete => k.min(count.saturating_sub(1)),
            StepEdit::InsertBefore => k,
        }
        .min(count.saturating_sub(1));
        if count <= 1 {
            p.all_steps = false;
        }
        p.fresh = true;
        Ok(())
    }

    /// Turns a phaser layer encoder for `attr` on the selection: Speed in
    /// BPM, Phase in degrees, Accel / Decel / Transition / Relative as
    /// fractions (1 = 100 %), Width in beats.
    pub fn nudge_layer(
        &mut self,
        show: &Show,
        layer: PhaserLayer,
        attr: &Attribute,
        delta: f32,
    ) -> Result<(), StateError> {
        self.layer_edit(show, layer, attr, delta, false)
    }

    /// Calculator on a phaser layer: sets the value (same units as
    /// `nudge_layer`) instead of adding to it. Phase is set with
    /// `phaser_phase` (Spread), as it fans over the selection.
    pub fn set_layer(
        &mut self,
        show: &Show,
        layer: PhaserLayer,
        attr: &Attribute,
        value: f32,
    ) -> Result<(), StateError> {
        if !value.is_finite() {
            return Err(StateError::Invalid("not a number".into()));
        }
        self.layer_edit(show, layer, attr, value, true)
    }

    fn layer_edit(
        &mut self,
        show: &Show,
        layer: PhaserLayer,
        attr: &Attribute,
        delta: f32,
        set: bool,
    ) -> Result<(), StateError> {
        // `set`: `delta` is the new value, not a change.
        let to = |cur: f32| if set { delta } else { cur + delta };
        let units = self.step_units(show);
        if units.is_empty() {
            return Err(StateError::NoSelection);
        }
        let delta = if delta.is_finite() { delta } else { 0.0 };
        if layer == PhaserLayer::Phase {
            if set {
                return Err(StateError::Invalid(
                    "set the phase with Phase x Thru y".into(),
                ));
            }
            if !units.iter().any(|u| self.moved(show, *u, attr)) {
                return Err(StateError::NoPhaser(attr.to_string()));
            }
            // Only the phasers that move this attribute: turning the Pan
            // phase must not shift a dimmer chase on the same fixtures.
            self.cook_preset_phasers(show, &units);
            let ids: BTreeSet<crate::model::PhaserId> = self
                .phaser_lines(show, &units)
                .into_iter()
                .filter_map(|i| match &self.programmer.lines[i].content {
                    LineContent::Phaser(p) if crate::phaser::attributes(p).contains(attr) => {
                        Some(p.id)
                    }
                    _ => None,
                })
                .collect();
            for id in ids {
                self.phaser_phase(show, PhaseOp::Fan(delta), Some(id))?;
            }
            return Ok(());
        }
        self.cook_preset_phasers(show, &units);
        let all = self.programmer.all_steps;
        let k = self.programmer.phaser_step;
        let lines: Vec<usize> = self
            .phaser_lines(show, &units)
            .into_iter()
            .filter(|i| {
                self.programmer.lines[*i]
                    .phaser(show)
                    .is_some_and(|p| crate::phaser::attributes(p).contains(attr))
            })
            .collect();
        if lines.is_empty() {
            return Err(StateError::NoPhaser(attr.to_string()));
        }
        for i in lines {
            let LineContent::Phaser(p) = &mut self.programmer.lines[i].content else {
                continue;
            };
            let n = p.steps.len();
            let which: Vec<usize> = if all {
                (0..n).collect()
            } else if k < n {
                vec![k]
            } else {
                vec![]
            };
            match layer {
                PhaserLayer::Speed => {
                    let base = p.bpm;
                    let l = p.layers.entry(attr.clone()).or_default();
                    let cur = l.bpm.unwrap_or(base);
                    l.bpm = Some(to(cur).clamp(0.0, 6000.0));
                }
                PhaserLayer::Phase => {}
                PhaserLayer::Measure => {
                    // Musical values (Moriz, 9 Dec): a turn of a quarter
                    // beat or more lands on quarter beats, a smaller one
                    // on eighths (from 2.7, +0.25 makes 2.75, -0.25 2.5).
                    if set {
                        p.measure = Some(((delta / 0.125).round() * 0.125).clamp(0.125, 64.0));
                        continue;
                    }
                    let grid = if delta.abs() >= 0.25 { 0.25 } else { 0.125 };
                    let cur = p.cycle_beats() / grid;
                    let base = if delta >= 0.0 {
                        cur.floor()
                    } else {
                        cur.ceil()
                    };
                    let m = base * grid + delta;
                    let m = (m / 0.125).round() * 0.125;
                    p.measure = Some(m.clamp(0.125, 64.0));
                }
                PhaserLayer::Accel | PhaserLayer::Decel => {
                    let at = usize::from(layer == PhaserLayer::Decel);
                    for s in which {
                        let st = &mut p.steps[s];
                        let mut e = st.ease.get(attr).copied().unwrap_or([st.accel, st.decel]);
                        e[at] = to(e[at]).clamp(-1.0, 2.0);
                        st.ease.insert(attr.clone(), e);
                        st.own.insert(if at == 0 {
                            crate::model::StepField::Accel
                        } else {
                            crate::model::StepField::Decel
                        });
                    }
                }
                PhaserLayer::Transition => {
                    let base = p.transition;
                    for s in which {
                        let st = &mut p.steps[s];
                        st.transition = Some(to(st.transition.unwrap_or(base)).clamp(0.0, 1.0));
                        st.own.insert(crate::model::StepField::Transition);
                    }
                }
                PhaserLayer::Width => {
                    // MA3 Width per attribute: in a phaser that moves more
                    // than this attribute, only its own timing changes.
                    let base = p.width;
                    let alone = crate::phaser::attributes(p).iter().any(|a| a != attr);
                    for s in which {
                        let st = &mut p.steps[s];
                        let cur = st.width.unwrap_or(base);
                        if alone {
                            let w = st.widths.get(attr).copied().unwrap_or(cur);
                            st.widths.insert(attr.clone(), to(w).clamp(0.0, 16.0));
                        } else {
                            st.width = Some(to(cur).clamp(0.0, 16.0));
                            st.widths.clear();
                        }
                        st.own.insert(crate::model::StepField::Width);
                    }
                }
                PhaserLayer::Relative => {
                    for s in which {
                        let st = &mut p.steps[s];
                        let v = st.relative.get(attr).copied().unwrap_or(0.0);
                        st.relative.insert(attr.clone(), to(v).clamp(-1.0, 1.0));
                    }
                }
            }
        }
        self.programmer.fresh = true;
        Ok(())
    }

    /// MA3 Sync (encoder bar): on, programmer phasers share the clock; off,
    /// they run from step 1 when they start.
    pub fn set_programmer_sync(&mut self, on: bool) {
        self.programmer.sync_off = !on;
        for l in self
            .programmer
            .lines
            .iter_mut()
            .chain(self.programmer.inactive_lines.iter_mut())
        {
            if let LineContent::Phaser(p) = &mut l.content {
                p.sync = on;
            }
        }
    }
}
